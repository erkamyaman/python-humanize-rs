# python-humanize-rs

Python's [humanize](https://github.com/python-humanize/humanize) for Rust: file sizes, numbers,
durations and dates in plain words, in its 36 languages. It gives the same answers as humanize
4.17.0 on all 53,467 calls recorded from it, error messages included. The known differences are
listed under [Where it differs](#where-it-differs).

humanize is the Python library for "3.0 MB", "1.2 million" and "5 minutes ago" (13.0 million PyPI
downloads a week, 774 GitHub stars, measured 2026-12-06). In Rust these pieces live in separate
crates with their own rules ([`humansize`](https://crates.io/crates/humansize) for sizes,
[`timeago`](https://crates.io/crates/timeago) and
[`chrono-humanize`](https://crates.io/crates/chrono-humanize) for times, mostly English only).
This crate gives you all of humanize in one place, with humanize's own translations and its exact
rounding, so a Rust service prints the same text as the Python one next to it.

```toml
[dependencies]
python-humanize-rs = { git = "https://github.com/erkamyaman/python-humanize-rs" }
```

```rust
use python_humanize_rs::{
    intcomma, intword, naturaldelta, naturalsize, naturaltime, precisedelta, DateTime,
    IntWordOptions, Locale, NaturalDeltaOptions, NaturalSizeOptions, NaturalTimeOptions,
    PreciseDeltaOptions, TimeDelta,
};

assert_eq!(naturalsize(3_000_000, &NaturalSizeOptions::default()).unwrap(), "3.0 MB");
let binary = NaturalSizeOptions { binary: true, ..Default::default() };
assert_eq!(naturalsize(3000, &binary).unwrap(), "2.9 KiB");

assert_eq!(intcomma(1_234_567, None), "1,234,567");
assert_eq!(intword(1_200_000_000, &IntWordOptions::default()).unwrap(), "1.2 billion");

let d = TimeDelta::from_secs(150).unwrap();
assert_eq!(naturaldelta(d, &NaturalDeltaOptions::default()).unwrap(), "2 minutes");
let d = TimeDelta::new(2, 3633, 123_000).unwrap();
assert_eq!(
    precisedelta(d, &PreciseDeltaOptions::default()).unwrap(),
    "2 days, 1 hour and 33.12 seconds"
);

let now = DateTime::new(2023, 11, 14, 22, 13, 20, 0).unwrap();
let then = DateTime::new(2023, 11, 14, 22, 8, 20, 0).unwrap();
let options = NaturalTimeOptions { when: Some(now), ..Default::default() };
assert_eq!(naturaltime(then, &options).unwrap(), "5 minutes ago");

let fr = Locale::new("fr_FR").unwrap();
assert_eq!(fr.naturalsize(3_000_000, &NaturalSizeOptions::default()).unwrap(), "3.0 Mo");
assert_eq!(fr.intword(1_200_000_000, &IntWordOptions::default()).unwrap(), "1,2 milliards");
```

> [!IMPORTANT]
> **No crypto token.** This project has no coin or token, and never will. Any token using its name or mine (for example on pump.fun) is not mine: I did not create it, I don't endorse it, and I take no money from it. Don't buy it.

## The API

- Every humanize function, with humanize's name: `naturalsize`, `intcomma`, `intword`,
  `ordinal`, `apnumber`, `fractional`, `scientific`, `clamp`, `metric`, `naturaldelta`,
  `naturaltime`, `naturalday`, `naturaldate`, `precisedelta`, `natural_list`.
- A free function answers in English. The same function as a method of a `Locale`
  (`Locale::new("de_DE")?`) answers in that language. `LOCALES` lists the 36 with translations;
  `Locale::new` reads locale names the way humanize's `activate` does (`"fr"`, `"iw"`,
  `"ar_SA.UTF-8"`).
- Optional parameters are options structs (`NaturalSizeOptions`, `PreciseDeltaOptions`, ...)
  whose `Default` is humanize's default.
- Numbers are `impl Into<Number>`: any Rust integer or float, or a `Number` parsed from text
  (integers of any size, exact decimals like `"1.10"`, fractions like `"-7/2"`), since humanize
  takes Python ints of any size, `Decimal` and `Fraction`.
- Times use the crate's own `TimeDelta`, `Date` and `DateTime` (with an optional UTC offset), which
  follow Python's `datetime` rules: microsecond precision, the same range, the same rounding. A
  time without an offset is UTC, unless the options give a `local_offset`.
- A function returns `Result<_, Error>` where humanize itself raises for a value of the right type
  (a format string Python cannot apply, an unknown locale, a duration out of range, a number too
  large for a float). `Error::python_exception()` gives the Python class and `Display` gives
  Python's message.
- No `unsafe`, no dependencies.

For the full reference, run `cargo doc --open`.

## How it is checked

The port is checked against humanize itself, not against a reading of its source. Every call
below was run in humanize 4.17.0 (commit `a950045`) on CPython 3.13, and the result or the
exception it raised was recorded:

| Source | Calls |
| --- | ---: |
| humanize's own test suite (878 tests), run through a recording adapter (`record --from-tests`) | 1,219 |
| generated inputs: every function, every option, all 36 locales, huge ints, `Decimal`, `Fraction`, NaN and infinities, aware datetimes, other time zones, wrong-typed arguments | 52,248 |
| **total** | **53,467** |

Results are compared exactly: return values, and the class and message of every exception
(`ValueError: cannot convert float NaN to integer`, `KeyError: 'D'`), with the clock pinned.

| Check | Result |
| --- | --- |
| recorded calls | 53,467 / 53,467 match exactly (4,872 of them are exceptions) |
| fuzzing (`rust-anything fuzz`, 12 seeds) | 94,755 new calls, 0 differences |
| new calls, most of them recorded ones with something changed | 103,550 asked, 103,262 give the same text or the same error (class and message). The other 288 are of kinds named under [Where it differs](#where-it-differs) |
| `rust-anything gate` | passes: fmt, clippy, tests, behavior, and held-out inputs the recording does not contain (a new random set each run) |

What the recording does not show:

- All calls ran with `TZ=UTC`, except 1,107 in nine other time zones with a fixed offset. None ran
  in a time zone with summer time.
- The calls reach the crate through `verify/`, a layer for the tests that reads text, `None` and
  booleans the way Python does and maps them onto the typed API. So they do not test what only a
  Rust program meets: which texts parse as a `Number`, the system clock, a number too large for the
  functions that return a plain `String`. That is covered by a few examples in the docs at most.
- Two calls from humanize's tests give `natural_list` a generator and a dict view. The recording
  cannot hold those, so the two calls only test a stand-in.
- Calls with a known difference are not in the recording. They are listed under
  [Where it differs](#where-it-differs).

Run the replay yourself, no Python needed:

```sh
cargo test -p python-humanize-verify --test recorded -- --nocapture
```

It prints `53467/53467 cases match, 0 known differences, 0 mismatches`. Re-running the
comparison against humanize itself (clones 4.17.0 into a venv, compiles its translations, and runs
the recorded calls through both) needs Python 3.11+ and
[Rust Anything](https://github.com/erkamyaman/rust-anything) 5.1.1:

```sh
npm i -g rust-anything@5.1.1
scripts/verify.sh
```

CI runs both on every push. `scripts/record.sh` records the cases again from scratch.

## Speed

On the same inputs, python-humanize-rs is faster than humanize on 8 of 10 commonly used functions,
2.07x faster by geometric mean. `intcomma` is about even and `intword` is a little slower.
Nanoseconds per call, lower is better:

| Function | Inputs | humanize | python-humanize-rs | Speedup |
|---|---:|---:|---:|---:|
| `precisedelta` | 2,348 | 6628 | 1430 | 4.63x |
| `naturaltime` | 1,262 | 2147 | 494 | 4.34x |
| `naturaldelta` | 2,286 | 939 | 271 | 3.46x |
| `metric` | 2,445 | 773 | 312 | 2.48x |
| `ordinal` | 341 | 478 | 194 | 2.46x |
| `fractional` | 506 | 1866 | 939 | 1.99x |
| `natural_list` | 10 | 226 | 140 | 1.61x |
| `naturalsize` | 1,822 | 712 | 621 | 1.15x |
| `intcomma` | 558 | 1027 | 992 | 1.04x |
| `intword` | 2,906 | 565 | 633 | 0.89x |

- **What is compared:** Python calling humanize with Rust calling this crate. There is no Python
  package, so a Python program does not get these numbers.
- **Inputs:** the recorded English calls in UTC with integers, floats, times or lists as arguments
  and a text of up to 1,000 characters as the answer. Exact decimals and fractions are not in it.
  Both sides first check every answer against the recorded one.
- **Timing:** 0.2 seconds of warm-up, then the fastest of 25 rounds of about 20 ms. Each side runs
  5 times, taking turns, and the best is kept.
- **Setup:** Apple M4, macOS. humanize 4.17.0 on Python 3.13.3, python-humanize-rs built in release
  mode with rustc 1.100.0. Measured 2026-12-29 while other programs were running.
- **Re-run:** `bench/run.sh`.

## Where it differs

What a normal program can meet:

- **A time without a time zone is UTC.** humanize takes it as local time of the machine. At 10:05
  in New York, humanize calls 10:00 "5 minutes ago" and this crate calls it "5 hours ago". In the
  evening there, "today" becomes "yesterday". Set `local_offset` in the options (seconds ahead of
  UTC, `-5 * 3600` for New York in winter) and the answers agree. It is one fixed offset in whole
  seconds: the crate knows no names of time zones and no summer time, so your program has to find
  the right offset.
- **Arguments are typed.** humanize accepts anything and has answers for it (`intcomma("1,234")`,
  `naturalsize("1e6")`, `clamp(True)`, a list where a number is expected). Here the types rule
  those out. The answers for such calls are still recorded and matched: `verify/` reads Python
  arguments the way humanize does (`int()`, `float()` and `str()` with their exact errors) and
  maps them onto the typed API. These have no counterpart: a number as the `%` format or as `when`,
  a function as the format of `clamp`, and a folder with your own translations.
- **Text becomes a number only when you parse it**, and it stays exact: `"1234.50"` parsed as a
  `Number` gives `1,234.50`, where `humanize.intcomma("1234.50")` gives `1,234.5`. Separators and
  spaces do not parse.
- **The locale is a value, not global state.** humanize's `activate()` changes the language for
  the whole process; here you call the function on a `Locale`. Python's `locale.setlocale`, which
  changes the names of months in `naturalday`, has no counterpart.
- **The current time is an option.** humanize reads `datetime.now()`; the time functions here take
  `now` / `when` in their options and read the system clock (as UTC) only when it is `None`.
- **`natural_list` writes its items as Rust does**: `1.0` becomes `1`, `True` becomes `true`.
  `Number::from(1.0)` gives Python's text.

What only rare calls meet:

- **Integers and fractions too large for a float** (about 1.8e308). `naturalsize`, `intword`,
  `clamp` and `metric` return humanize's `OverflowError`. `ordinal`, `apnumber`, `intcomma`,
  `scientific` and `fractional` return a plain `String` and cannot fail: the first three write all
  the digits, the last two `+Inf`. Python's limit of 4,300 digits does not exist in `intcomma`.
- **`metric` of a `Decimal` below 1** is a `TypeError` in humanize. Here `0.5` is `500 m`. An exact
  number too small for a float is `0.00`, where humanize raises `math domain error`.
- **A format with a width or a precision above 10,000,000** is an error. Python goes up to
  2,147,483,647, and some of its errors above that have another text. Exact decimals with an
  exponent above about 2 billion do not parse.
- **What Python asks the operating system.** Date codes follow the C library of Linux (glibc), so
  `%P` is `am`, and an unknown code like `%Q` stays as it is. Python on a Mac gives `P` and `Q`. The
  recording was made on a Mac, so it holds only codes where both should give the same text, and the
  Linux side is not measured. Widths (`%5d`) and capitals (`%^b`), which only Linux knows, are
  copied as they are. A Mac also finds a language written as `TLH`, because its file system ignores
  capitals. Here the name is `tlh`.
- **The answers are those of Python 3.13.** Asked again with Python 3.15.0, 981 of the recorded calls
  have another answer: 911 times only the text of an error, and 70 times 3.15 accepts a format that
  3.13 rejects, such as `{:_}` for a `Decimal`. No call that gives a text in both gives another one.
- **`clamp` formats** can read `{0.real}`, `{0.imag}`, `{0.numerator}` and `{0.denominator}`, but no
  other attribute (`{0.__class__}`).
- **Two times with a UTC offset** are compared exactly here. humanize first turns them into local
  clock time, and through a float: across a change to summer time 6 hours become 7, and in a year
  like 2243 the microseconds can be off by one or more.

## What the port had to match

22 behaviors of humanize (and of the Python underneath it) that a straightforward port gets wrong.
Each of them has at least one recorded call:

**Numbers**

- `round()` rounds half to even on the binary value, and `int / int` is correctly rounded rather
  than `float(a) / float(b)`, which shows in `intword(999999999999999999999999)`.
- `repr(float)` breaks a tie between two shortest digit strings toward even:
  `intcomma(995546687308442.25)` is `995,546,687,308,442.2`, where Rust's `{:e}` gives `.3`.
- `naturalsize(999999)` first picks kB (`math.log(999999, 1000) < 2`), formats `1000.0`, sees it
  reached the base and steps up to `1.0 MB`. `naturalsize(nan)` raises `ValueError: cannot convert
  float NaN to integer` because `min(nan, 10)` is NaN; `naturalsize(inf)` is `inf QB`.
- `intword` compares its rounded float with `10**67` exactly, and no float equals `10**67`, so a
  value just under a googol never rolls up into "googol". It runs `float()` on its own formatted
  output, so `format="%.1f%%"` raises `could not convert string to float: '1.0%'`.
- `%` formatting zero-pads infinities (`'%08.2f' % inf` is `00000inf`), and with `'{:08,}'` the
  padding zeros are grouped too: `format(1234, '08,')` is `0,001,234`.
- `ordinal` uses Python's floor modulo, so `ordinal(-3)` is `-3th`.
- `intcomma` formats `Decimal` and `Fraction` exactly: `Decimal('1.10')` stays `1.10` and
  `Decimal('-0')` with 2 digits is `-0.00`. In `de_DE`, the string `"1234567.125"` loses its dots
  and becomes `1.234.567.125,00`.
- `metric` with `precision=0` on a value of 1e33 or more asks `scientific` for `-1` digits and
  raises `Format specifier missing precision`.
- `fractional` uses `Fraction(x).limit_denominator(1000)` on the exact binary value.
- `clamp` formats its value with `str.format`, so a `bool` prints as `True` with an empty spec
  and as `1` with any other.

**Durations and dates**

- `timedelta(seconds=x)` rounds half to even on the total microseconds: 1.5e-6 s and 2.5e-6 s
  both become 2 µs. `naturaldelta` of 150 s is "2 minutes" (2.5 rounds to 2), and so is 90 s.
- A `timedelta` out of range has two messages: past the C int range of days it is `Python int too
  large to convert to C int`, below that `days=1157407407; must have magnitude <= 999999999`.
- `naturaltime` and `precisedelta` always compute `now - value`, even though `precisedelta` never
  uses it, so `precisedelta(timedelta(days=999999999))` raises `OverflowError: date value out of
  range`.
- In `precisedelta`, a `continue` on the years line skips the stop at the minimum unit: 46.22 s
  with `minimum_unit="years"` is `0 years and 46222395 microseconds`. It reads its formatted
  number back with `int()` first, so `"%.0f"` gives an int and `"%#.0f"` a float. Months come
  from `divmod(days, 30.5)`.
- `suppress="days"` is a string, so Python walks it letter by letter and raises `KeyError: 'D'`.
- `naturaldelta` checks `minimum_unit` before it reads the value; `naturaltime` and
  `precisedelta` read the value first.
- `naturaldate` adds the year from 153 days away (the threshold is `5*365/12`), and for an aware
  datetime `naturalday` works out "today" in that datetime's own offset.

**Locales**

- `activate("fr")` loads `fr_FR`'s translations, but the separators stay `,` and `.`, because
  they are looked up by the name exactly as given.
- Locale names go through `locale.normalize`'s alias table: `"iw"` is Hebrew, `"français"` is
  `fr_FR`, `"ar_SA.UTF-8"` is `ar`. `normalize` stops at the first alias it finds even when that
  alias has no catalog, so some dead entries have to stay in the table.
- The language is used as a folder path: `"./fr_FR"` loads, `"xx/../fr_FR"` does not, and
  `"fr_FR/../de_DE"` loads German with French as its fallback.
- `"C"`, `"POSIX"` and `""` raise `FileNotFoundError`, but anything starting with `en` is English.
- Plural forms are each catalog's own `Plural-Forms` rule, compiled from the `.mo` files.

## Versions

`0.1.x` matches humanize 4.17.0. A new humanize release means recording again
(`scripts/record.sh`), porting what changed until every case matches, and a new minor version
here. Bug fixes that bring an answer closer to humanize are patch releases.

## License

MIT, like humanize. This crate is a port of humanize, Copyright (c) 2010-2020 Jason Moiron and
Contributors; see [LICENSE](https://github.com/erkamyaman/python-humanize-rs/blob/main/LICENSE).
Its translations come from humanize's locale files and keep their authors' copyright.

Ported and verified with [Rust Anything](https://github.com/erkamyaman/rust-anything).
