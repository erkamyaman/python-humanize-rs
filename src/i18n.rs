//! Port of humanize's `src/humanize/i18n.py`: locales, translation lookup and separators.

use crate::Error;
use crate::catalogs::CATALOGS;
use crate::locale_alias::LOCALE_ALIAS;

/// One compiled translation catalog (a `.mo` file), as Python's `gettext` reads it.
#[derive(Debug)]
pub(crate) struct Catalog {
    pub(crate) name: &'static str,
    pub(crate) plural: fn(i64) -> i64,
    /// Singular messages, sorted by key. A key with context is `"context\u{4}message"`.
    pub(crate) messages: &'static [(&'static str, &'static str)],
    /// Plural messages, sorted by their singular form, with one translation per plural index.
    pub(crate) plurals: &'static [(&'static str, &'static [&'static str])],
}

impl Catalog {
    fn message(&self, key: &str) -> Option<&'static str> {
        self.messages
            .binary_search_by(|(k, _)| (*k).cmp(key))
            .ok()
            .map(|i| self.messages[i].1)
    }

    fn plural_form(&self, key: &str, index: i64) -> Option<&'static str> {
        let i = self.plurals.binary_search_by(|(k, _)| (*k).cmp(key)).ok()?;
        let index = usize::try_from(index).ok()?;
        self.plurals[i].1.get(index).copied()
    }

    /// `GNUTranslations.gettext` without the fallback: the message, else the form a plural
    /// entry has for 1.
    fn gettext(&self, key: &str) -> Option<&'static str> {
        self.message(key)
            .or_else(|| self.plural_form(key, (self.plural)(1)))
    }
}

/// The names of the locales humanize ships translations for, sorted.
pub const LOCALES: &[&str] = &[
    "ar", "bn_BD", "ca_ES", "da_DK", "de_DE", "el_GR", "eo", "es_ES", "eu", "fa_IR", "fi_FI",
    "fr_FR", "he_IL", "hu_HU", "id_ID", "it_IT", "ja_JP", "ko_KR", "lv", "nb", "nl_NL", "pl_PL",
    "pt_BR", "pt_PT", "ru_RU", "si_LK", "sk_SK", "sl_SI", "sv_SE", "tlh", "tr_TR", "uk_UA", "uz",
    "vi_VN", "zh_CN", "zh_HK",
];

/// A language to humanize in: English (the default, no translation) or one of humanize's
/// [`LOCALES`].
///
/// Every function of this crate is also a method of `Locale`, which answers in that language:
///
/// ```
/// use python_humanize_rs::Locale;
/// let fr = Locale::new("fr_FR").unwrap();
/// assert_eq!(fr.apnumber(5), "cinq");
/// ```
#[derive(Debug, Clone, Default)]
pub struct Locale {
    name: Option<String>,
    /// The catalogs `gettext.translation` found, in order: the first answers, the others are its
    /// fallbacks.
    catalogs: Vec<&'static Catalog>,
}

impl PartialEq for Locale {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self
                .catalogs
                .iter()
                .map(|c| c.name)
                .eq(other.catalogs.iter().map(|c| c.name))
    }
}

impl Eq for Locale {}

impl Locale {
    /// English: no translation, `,` between thousands and `.` before decimals.
    ///
    /// ```
    /// use python_humanize_rs::Locale;
    /// assert_eq!(Locale::english().name(), None);
    /// ```
    pub fn english() -> Locale {
        Locale::default()
    }

    /// The locale `name`, as `humanize.activate(name)` finds it. A name starting with `en` is
    /// English. Any other name is resolved like Python's `gettext.translation`: normalized with
    /// `locale.normalize` (its alias table, the encoding and the `@modifier`), then tried as
    /// `language_TERRITORY` and `language`, so `fr` and `fr_FR.UTF-8` load the `fr_FR` catalog.
    /// A name that finds no catalog is [`Error::LocaleNotFound`].
    ///
    /// The separators follow the name as given, as in humanize: `fr` translates like `fr_FR` but
    /// keeps `,` and `.`.
    ///
    /// ```
    /// use python_humanize_rs::Locale;
    /// let fr = Locale::new("fr").unwrap();
    /// assert_eq!(fr.name(), Some("fr"));
    /// assert_eq!(fr.thousands_separator(), ",");
    /// assert_eq!(Locale::new("en_GB").unwrap(), Locale::english());
    /// assert!(Locale::new("xx_XX").is_err());
    /// ```
    pub fn new(name: &str) -> Result<Locale, Error> {
        if name.starts_with("en") {
            return Ok(Locale::english());
        }
        let catalogs = find_catalogs(name);
        if catalogs.is_empty() {
            return Err(Error::LocaleNotFound(name.to_string()));
        }
        Ok(Locale {
            name: Some(name.to_string()),
            catalogs,
        })
    }

    /// The name this locale was created with, `None` for English.
    ///
    /// ```
    /// use python_humanize_rs::Locale;
    /// assert_eq!(Locale::new("de").unwrap().name(), Some("de"));
    /// ```
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// The thousands separator: `,`, or the locale's own (`.` for `de_DE`, a space for `fr_FR`).
    ///
    /// ```
    /// use python_humanize_rs::Locale;
    /// assert_eq!(Locale::new("de_DE").unwrap().thousands_separator(), ".");
    /// ```
    pub fn thousands_separator(&self) -> &'static str {
        match self.name.as_deref() {
            Some("de_DE" | "it_IT" | "pt_BR" | "tr_TR") => ".",
            Some("fr_FR" | "hu_HU" | "lv") => " ",
            _ => ",",
        }
    }

    /// The decimal separator: `.`, or `,` for the locales that use it.
    ///
    /// ```
    /// use python_humanize_rs::Locale;
    /// assert_eq!(Locale::new("fr_FR").unwrap().decimal_separator(), ",");
    /// ```
    pub fn decimal_separator(&self) -> &'static str {
        match self.name.as_deref() {
            Some("de_DE" | "fr_FR" | "it_IT" | "pt_BR" | "hu_HU" | "lv" | "tr_TR") => ",",
            _ => ".",
        }
    }

    /// `_gettext`: the translation of `message`, or `message`.
    pub(crate) fn gettext<'a>(&self, message: &'a str) -> &'a str {
        self.catalogs
            .iter()
            .find_map(|c| c.gettext(message))
            .unwrap_or(message)
    }

    /// `_ngettext`: the translation of `singular`/`plural` for `n`.
    pub(crate) fn ngettext<'a>(&self, singular: &'a str, plural: &'a str, n: i64) -> &'a str {
        self.catalogs
            .iter()
            .find_map(|c| c.plural_form(singular, (c.plural)(n)))
            .unwrap_or(if n == 1 { singular } else { plural })
    }

    /// `_pgettext`: the translation of `message` in `context`.
    pub(crate) fn pgettext<'a>(&self, context: &str, message: &'a str) -> &'a str {
        if self.catalogs.is_empty() {
            return message;
        }
        let key = format!("{context}\u{4}{message}");
        self.catalogs
            .iter()
            .find_map(|c| c.gettext(&key))
            .unwrap_or(message)
    }
}

/// `gettext.find(..., [name], all=True)`: the catalogs every expansion of the normalized name
/// finds, first match first.
fn find_catalogs(name: &str) -> Vec<&'static Catalog> {
    let expansions = match normalize(name) {
        Some(language_territory) => expand_lang(language_territory),
        None => expand_lang(name),
    };
    let mut found: Vec<&'static Catalog> = Vec::new();
    for lang in &expansions {
        if let Some(c) = catalog_at(lang) {
            if !found.iter().any(|f| f.name == c.name) {
                found.push(c);
            }
        }
    }
    found
}

fn alias(key: &str) -> Option<(&'static str, &'static str)> {
    let i = LOCALE_ALIAS
        .binary_search_by(|(k, ..)| (*k).cmp(key))
        .ok()?;
    Some((LOCALE_ALIAS[i].1, LOCALE_ALIAS[i].2))
}

/// `locale.normalize(name)`: the language and territory of the alias it finds, or `None` when
/// it returns the name unchanged. The codeset and modifier it adds never name a catalog.
fn normalize(name: &str) -> Option<&'static str> {
    let code = name.to_lowercase().replace(':', ".");
    let (code, modifier) = code.split_once('@').unwrap_or((&code, ""));
    let mut parts = code.split('.');
    let langname = parts.next().unwrap_or_default();
    let encoding = parts.next().unwrap_or_default();
    let with_modifier = |s: &str| {
        if modifier.is_empty() {
            s.to_string()
        } else {
            format!("{s}@{modifier}")
        }
    };
    let mut lang_enc = langname.to_string();
    if !encoding.is_empty() {
        lang_enc.push('.');
        lang_enc.push_str(&encoding.replace(['-', '_'], ""));
    }
    if let Some((found, _)) = alias(&with_modifier(&lang_enc)) {
        return Some(found);
    }
    if !modifier.is_empty() {
        if let Some((found, own)) = alias(&lang_enc) {
            if own.is_empty() || own == modifier {
                return Some(found);
            }
        }
    }
    if !encoding.is_empty() {
        if let Some((found, _)) = alias(&with_modifier(langname)) {
            return Some(found);
        }
        if !modifier.is_empty() {
            if let Some((found, own)) = alias(langname) {
                if own.is_empty() || own == modifier {
                    return Some(found);
                }
            }
        }
    }
    None
}

/// `gettext._expand_lang` after normalizing: every combination of the territory, codeset and
/// modifier the name has, most specific first.
fn expand_lang(loc: &str) -> Vec<String> {
    let cut = |s: &str, c: char| match s.find(c) {
        Some(p) => (s[..p].to_string(), s[p..].to_string()),
        None => (s.to_string(), String::new()),
    };
    let (loc, modifier) = cut(loc, '@');
    let (loc, codeset) = cut(&loc, '.');
    let (language, territory) = cut(&loc, '_');
    let parts = [&codeset, &territory, &modifier];
    let mask = parts
        .iter()
        .enumerate()
        .filter(|(_, p)| !p.is_empty())
        .fold(0, |m, (i, _)| m | 1 << i);
    let mut out: Vec<String> = Vec::new();
    for i in (0..=mask).rev().filter(|i| i & !mask == 0) {
        let mut val = language.clone();
        for bit in [1, 0, 2] {
            if i & 1 << bit != 0 {
                val.push_str(parts[bit]);
            }
        }
        if !out.contains(&val) {
            out.push(val);
        }
    }
    out
}

/// The catalog at `<locale dir>/<lang>/LC_MESSAGES/humanize.mo`, walking `.`, `..` and empty
/// components the way the file system does inside humanize's package folder.
fn catalog_at(lang: &str) -> Option<&'static Catalog> {
    #[derive(Clone, Copy)]
    enum Node {
        Site,
        Package,
        LocaleDir,
        Catalog(usize),
        Messages(usize),
        Mo(usize),
    }
    if lang.starts_with('/') {
        return None;
    }
    let mut node = Node::LocaleDir;
    for part in lang.split('/').chain(["LC_MESSAGES", "humanize.mo"]) {
        node = match (node, part) {
            (Node::Mo(_), _) => return None,
            (n, "" | ".") => n,
            (Node::Site, "humanize") | (Node::LocaleDir, "..") => Node::Package,
            (Node::Package, "..") => Node::Site,
            (Node::Package, "locale") | (Node::Catalog(_), "..") => Node::LocaleDir,
            (Node::LocaleDir, name) => Node::Catalog(CATALOGS.iter().position(|c| c.name == name)?),
            (Node::Catalog(i), "LC_MESSAGES") => Node::Messages(i),
            (Node::Messages(i), "..") => Node::Catalog(i),
            (Node::Messages(i), "humanize.mo") => Node::Mo(i),
            _ => return None,
        };
    }
    match node {
        Node::Mo(i) => Some(CATALOGS[i]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(name: &str) -> Vec<&'static str> {
        find_catalogs(name).iter().map(|c| c.name).collect()
    }

    #[test]
    fn names_resolve_like_python_gettext() {
        let cases: &[(&str, &[&str])] = &[
            ("fr", &["fr_FR"]),
            ("FR_fr.utf8@euro", &["fr_FR"]),
            ("de_DE:ISO-8859-1", &["de_DE"]),
            ("iw", &["he_IL"]),
            ("français", &["fr_FR"]),
            ("pt", &["pt_PT"]),
            ("ar_SA.UTF-8", &["ar"]),
            ("eo_x:y", &["eo"]),
            ("./fr_FR", &["fr_FR"]),
            ("../locale/it_IT", &["it_IT"]),
            ("fr_FR/../de_DE", &["de_DE", "fr_FR"]),
            ("xx/../fr_FR", &[]),
            ("TLH", &[]),
            ("zh_TW", &[]),
            ("C", &[]),
            ("POSIX", &[]),
            ("", &[]),
        ];
        for (name, want) in cases {
            assert_eq!(found(name), *want, "{name:?}");
        }
    }

    #[test]
    fn fallback_catalog_answers_what_the_first_lacks() {
        let both = Locale::new("fr_FR/../de_DE").unwrap();
        let de = Locale::new("de_DE").unwrap();
        assert_eq!(both.gettext("today"), de.gettext("today"));
        assert_eq!(both.thousands_separator(), ",");
    }
}
