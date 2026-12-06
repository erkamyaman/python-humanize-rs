"""Routes humanize's own tests through humanize_verify, so `record --from-tests` records them.

Each `humanize.<function>` the tests call goes to the adapter with the locale active at the time
and the current time (frozen by freezegun in most tests). Calls the adapter cannot stand for (a
callable `clamp` format, a locale whose catalog a test replaced) go to humanize unchanged.
"""

from __future__ import annotations

import datetime as dt
import functools
import gettext
from pathlib import Path

import humanize
import humanize_verify
from humanize import i18n

_LOCALE_DIR = Path(i18n.__file__).parent / "locale"
_SHIPPED: dict[str, gettext.NullTranslations] = {}


def _routable_locale():
    locale = getattr(i18n._CURRENT, "locale", None)
    if locale is None:
        return True, None
    if not (_LOCALE_DIR / locale).is_dir():
        return False, locale
    if locale not in _SHIPPED:
        _SHIPPED[locale] = gettext.translation("humanize", _LOCALE_DIR, [locale])
    active = i18n._TRANSLATIONS.get(locale)
    same = active is None or getattr(active, "_catalog", None) == _SHIPPED[locale]._catalog
    return same, locale


def _route(name, *, localized, clocked):
    original = getattr(humanize, name)
    adapter = getattr(humanize_verify, name)

    @functools.wraps(original)
    def call(*args, **kwargs):
        ok, locale = _routable_locale()
        if not ok or (name == "clamp" and callable(kwargs.get("format", args[1] if len(args) > 1 else None))):
            return original(*args, **kwargs)
        lead = []
        if localized:
            lead.append(locale)
        if clocked:
            lead.append(dt.datetime.now())
        return adapter(*lead, *args, **kwargs)

    return call


_LOCALIZED = ["naturalsize", "ordinal", "intcomma", "intword", "apnumber", "naturaldelta"]
_CLOCKED = ["naturaltime", "naturalday", "naturaldate", "precisedelta"]
_PLAIN = ["natural_list", "fractional", "scientific", "clamp", "metric"]

for _name in _LOCALIZED:
    setattr(humanize, _name, _route(_name, localized=True, clocked=False))
for _name in _CLOCKED:
    setattr(humanize, _name, _route(_name, localized=True, clocked=True))
for _name in _PLAIN:
    setattr(humanize, _name, _route(_name, localized=False, clocked=False))
