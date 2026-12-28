# python-humanize-rs

Python's [humanize](https://github.com/python-humanize/humanize) for Rust: file sizes, numbers,
durations and dates in plain words, in its 36 languages. It gives the same answers as humanize
4.17.0 on all 43,911 calls recorded from it, error messages included.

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
  follow Python's `datetime` rules: microsecond precision, the same range, the same rounding.
- A function returns `Result<_, Error>` only where humanize itself raises for a value of the
  right type (a format string Python cannot apply, an unknown locale, a duration out of range).
  `Error::python_exception()` gives the Python class and `Display` gives Python's message.
- No `unsafe`, no dependencies.

For the full reference, run `cargo doc --open`.

## How it is checked

The port is checked against humanize itself, not against a reading of its source. Every call
below was run in humanize 4.17.0 (commit `a950045`) on CPython 3.13, and the result or the
exception it raised was recorded:

| Source | Calls |
| --- | ---: |
| humanize's own test suite (878 tests), run through a recording adapter (`record --from-tests`) | 1,219 |
| generated inputs: every function, every option, all 36 locales, huge ints, `Decimal`, `Fraction`, NaN and infinities, aware datetimes, wrong-typed arguments | 42,692 |
| **total** | **43,911** |

Results are compared exactly: return values, and the class and message of every exception
(`ValueError: cannot convert float NaN to integer`, `KeyError: 'D'`), with the clock pinned and
`TZ=UTC`.

| Check | Result |
| --- | --- |
| recorded calls | 43,911 / 43,911 match exactly (3,017 of them are exceptions) |
| fuzzing (`rust-anything fuzz`, 12 seeds) | 91,837 new calls, 0 differences |
| `rust-anything gate` | passes: fmt, clippy, tests, behavior, and held-out inputs the recording does not contain (a new random set each run) |

Run the replay yourself, no Python needed:

```sh
cargo test -p python-humanize-verify --test recorded -- --nocapture
```

It prints `43911/43911 cases match, 0 known differences, 0 mismatches`. Re-running the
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
2.05x faster by geometric mean. `intcomma` is about even and `intword` is a little slower.
Nanoseconds per call, lower is better:

| Function | Inputs | humanize | python-humanize-rs | Speedup |
|---|---:|---:|---:|---:|
| `precisedelta` | 2,288 | 6270 | 1311 | 4.78x |
| `naturaltime` | 1,237 | 2072 | 469 | 4.42x |
| `naturaldelta` | 2,283 | 904 | 266 | 3.40x |
| `ordinal` | 335 | 458 | 185 | 2.48x |
| `metric` | 2,429 | 744 | 337 | 2.21x |
| `fractional` | 506 | 1822 | 910 | 2.00x |
| `natural_list` | 10 | 216 | 137 | 1.58x |
| `naturalsize` | 1,723 | 686 | 591 | 1.16x |
| `intcomma` | 557 | 992 | 956 | 1.04x |
| `intword` | 2,826 | 535 | 601 | 0.89x |

- **What is compared:** Python calling humanize with Rust calling this crate. There is no Python
  package, so a Python program does not get these numbers.
- **Inputs:** the recorded English calls that return a value and whose arguments the typed API
  takes. Both sides first check every answer against the recorded one.
- **Timing:** 0.2 seconds of warm-up, then the fastest of 25 rounds of about 20 ms. Each side runs
  5 times, taking turns, and the best is kept.
- **Setup:** Apple M4, macOS. humanize 4.17.0 on Python 3.13.3, python-humanize-rs built in release
  mode with rustc 1.100.0. Measured 2026-12-28.
- **Re-run:** `bench/run.sh`.

## Where it differs

- **Arguments are typed.** humanize accepts anything and has answers for it (`intcomma("1,234")`,
  `naturalsize("1e6")`, `clamp(True)`, a list where a number is expected). Here the types rule
  those out. The answers for such calls are still recorded and matched: `verify/` reads Python
  arguments the way humanize does (`int()`, `float()` and `str()` with their exact errors) and
  maps them onto the typed API.
- **The locale is a value, not global state.** humanize's `activate()` changes the language for
  the whole process; here you call the function on a `Locale`.
- **The current time is an option.** humanize reads `datetime.now()`; the time functions here take
  `now` / `when` in their options and read the system clock (as UTC) only when it is `None`.

## What the port had to match

Behaviors of humanize (and of the Python underneath it) that a straightforward port gets wrong,
each caught by a recorded case:

**Numbers**

- `round()` rounds half to even on the binary value, and `int / int` is correctly rounded rather
  than `float(a) / float(b)`, which shows in `intword(999999999999999999999999)`.
- `repr(float)` breaks a tie between two shortest digit strings toward even:
  `repr(995546687308442.25)` is `995546687308442.2`, where Rust's `{:e}` gives `.3`.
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
