//! Port of humanize's `src/humanize/filesize.py`: byte counts as file sizes.

use crate::pyfmt::{self, Arg};
use crate::{Error, Locale, Number};

const DECIMAL: [&str; 10] = ["kB", "MB", "GB", "TB", "PB", "EB", "ZB", "YB", "RB", "QB"];
const BINARY: [&str; 10] = [
    "KiB", "MiB", "GiB", "TiB", "PiB", "EiB", "ZiB", "YiB", "RiB", "QiB",
];
const GNU: [&str; 10] = ["K", "M", "G", "T", "P", "E", "Z", "Y", "R", "Q"];

/// Options of [`naturalsize`].
#[derive(Debug, Clone, PartialEq)]
pub struct NaturalSizeOptions {
    /// Binary suffixes (`KiB`, `MiB`) with powers of 1024. Default: `false`.
    pub binary: bool,
    /// GNU `ls -sh` suffixes (`K`, `M`) with powers of 1024, overriding `binary`.
    /// Default: `false`.
    pub gnu: bool,
    /// The printf-style format of the number. Default: `"%.1f"`.
    pub format: String,
}

impl Default for NaturalSizeOptions {
    fn default() -> Self {
        NaturalSizeOptions {
            binary: false,
            gnu: false,
            format: "%.1f".into(),
        }
    }
}

impl Locale {
    /// `naturalsize`: a number of bytes as a file size (`3.0 MB`, `2.9 KiB`, `2.9K`).
    ///
    /// Fails when `format` is not a printf format Python can apply to one float (or its output
    /// does not read back as one), for a NaN (Python cannot pick a suffix for it), and for an
    /// integer or fraction too large for a float (Python's `OverflowError`).
    ///
    /// ```
    /// use python_humanize_rs::{Locale, NaturalSizeOptions};
    /// let fr = Locale::new("fr_FR").unwrap();
    /// assert_eq!(fr.naturalsize(3_000_000, &NaturalSizeOptions::default()).unwrap(), "3.0 Mo");
    /// ```
    pub fn naturalsize(
        &self,
        value: impl Into<Number>,
        options: &NaturalSizeOptions,
    ) -> Result<String, Error> {
        let gnu = options.gnu;
        let (suffix, base) = if gnu {
            (GNU, 1024.0)
        } else if options.binary {
            (BINARY, 1024.0)
        } else {
            (DECIMAL, 1000.0)
        };
        let bytes = value.into().python_float()?;
        let abs = bytes.abs();
        if abs == 1.0 && !gnu {
            return pyfmt::percent(self.gettext("%d Byte"), &[Arg::Int(bytes as i128)]);
        }
        if abs < base {
            let whole = bytes.trunc() as i128;
            return if gnu {
                Ok(format!("{whole}B"))
            } else {
                pyfmt::percent(self.gettext("%d Bytes"), &[Arg::Int(whole)])
            };
        }
        let log = abs.ln() / f64::ln(base);
        let capped = if (suffix.len() as f64) < log {
            suffix.len() as f64
        } else {
            log
        };
        if capped.is_nan() {
            return Err(Error::NanToInteger);
        }
        let scale = |exp: usize| {
            if base == 1000.0 {
                format!("1e{}", 3 * exp).parse().unwrap_or(f64::INFINITY)
            } else {
                2f64.powi(10 * exp as i32)
            }
        };
        let format = options.format.as_str();
        let mut exp = capped as usize;
        if exp < suffix.len() {
            let shown = pyfmt::percent(format, &[Arg::Float(abs / scale(exp))])?;
            if pyfmt::parse_float(&shown)?.abs() >= base {
                exp += 1;
            }
        }
        let number = pyfmt::percent(format, &[Arg::Float(bytes / scale(exp))])?;
        let space = if gnu { "" } else { " " };
        Ok(format!("{number}{space}{}", self.gettext(suffix[exp - 1])))
    }
}

/// `naturalsize` in English: `3.0 MB`, `2.9 KiB`, `2.9K`. See [`Locale::naturalsize`].
///
/// ```
/// use python_humanize_rs::{naturalsize, NaturalSizeOptions};
/// assert_eq!(naturalsize(3_000_000, &NaturalSizeOptions::default()).unwrap(), "3.0 MB");
/// let binary = NaturalSizeOptions { binary: true, ..Default::default() };
/// assert_eq!(naturalsize(3000, &binary).unwrap(), "2.9 KiB");
/// let gnu = NaturalSizeOptions { gnu: true, format: "%.3f".into(), ..Default::default() };
/// assert_eq!(naturalsize(3000, &gnu).unwrap(), "2.930K");
/// ```
pub fn naturalsize(
    value: impl Into<Number>,
    options: &NaturalSizeOptions,
) -> Result<String, Error> {
    Locale::english().naturalsize(value, options)
}
