//! Times python-humanize-rs from Rust on the selected inputs, each function called as the README shows:
//! the options struct is built in every call. Every answer is compared with the recorded one first.
//!
//! Usage: humanize-bench <inputs.jsonl> <out.json>

use std::hint::black_box;
use std::time::{Duration, Instant};

use python_humanize_rs::{self as h, DateTime, Gender, Number, TimeDelta, TimeValue, Unit};
use serde_json::{Value, json};

const NAMES: [&str; 10] = [
    "naturalsize",
    "intcomma",
    "intword",
    "ordinal",
    "naturaldelta",
    "naturaltime",
    "precisedelta",
    "natural_list",
    "fractional",
    "metric",
];
const WARM_UP: Duration = Duration::from_millis(200);
const ROUND: Duration = Duration::from_millis(20);
const ROUNDS: u32 = 25;

enum Input {
    Int(i64),
    Wide(i128),
    Big(Number),
    Float(f64),
    Delta(TimeDelta),
    Moment(DateTime),
    Strs(Vec<String>),
    Ints(Vec<i64>),
}

impl Input {
    fn number(&self) -> Number {
        match self {
            Input::Int(i) => (*i).into(),
            Input::Wide(i) => (*i).into(),
            Input::Big(n) => n.clone(),
            Input::Float(x) => (*x).into(),
            _ => unreachable!(),
        }
    }

    fn delta(&self) -> TimeDelta {
        match self {
            Input::Delta(d) => *d,
            Input::Int(i) => TimeDelta::from_secs(*i).unwrap(),
            Input::Float(x) => TimeDelta::from_secs_f64(*x).unwrap(),
            _ => unreachable!(),
        }
    }

    fn time(&self) -> TimeValue {
        match self {
            Input::Moment(t) => (*t).into(),
            Input::Delta(d) => (*d).into(),
            Input::Int(i) => (*i).into(),
            Input::Float(x) => (*x).into(),
            _ => unreachable!(),
        }
    }
}

struct Row {
    input: Input,
    binary: bool,
    gnu: bool,
    future: bool,
    months: bool,
    format: Option<String>,
    unit: Option<String>,
    digits: Option<usize>,
    gender: Gender,
    minimum_unit: Unit,
    suppress: Vec<Unit>,
    when: Option<DateTime>,
    defaults: bool,
    expect: String,
}

fn read(v: &Value) -> (String, Row) {
    let payload = &v["value"][1];
    let text = payload.as_str().unwrap_or_default();
    let input = match v["value"][0].as_str().unwrap() {
        "int" => match (text.parse::<i64>(), text.parse::<i128>()) {
            (Ok(i), _) => Input::Int(i),
            (_, Ok(i)) => Input::Wide(i),
            _ => Input::Big(text.parse().unwrap()),
        },
        "float" => Input::Float(text.parse().unwrap()),
        "timedelta" => {
            let n = |i: usize| payload[i].as_i64().unwrap();
            Input::Delta(TimeDelta::new(n(0), n(1), n(2)).unwrap())
        }
        "datetime" => Input::Moment(text.parse().unwrap()),
        "strs" => Input::Strs(serde_json::from_value(payload.clone()).unwrap()),
        "ints" => Input::Ints(serde_json::from_value(payload.clone()).unwrap()),
        other => panic!("{other}"),
    };
    let o = &v["options"];
    let s = |k: &str| o[k].as_str().map(String::from);
    let row = Row {
        input,
        binary: o["binary"].as_bool().unwrap_or(false),
        gnu: o["gnu"].as_bool().unwrap_or(false),
        future: o["future"].as_bool().unwrap_or(false),
        months: o["months"].as_bool().unwrap_or(true),
        format: s("format"),
        unit: s("unit"),
        digits: o["ndigits"]
            .as_u64()
            .or(o["precision"].as_u64())
            .map(|n| n as usize),
        gender: match o["gender"].as_str() {
            None | Some("male") => Gender::Male,
            _ => Gender::Female,
        },
        minimum_unit: s("minimum_unit").map_or(Unit::Seconds, |u| u.parse().unwrap()),
        suppress: o["suppress"]
            .as_array()
            .map(|units| {
                units
                    .iter()
                    .map(|u| u.as_str().unwrap().parse().unwrap())
                    .collect()
            })
            .unwrap_or_default(),
        when: s("when").map(|t| t.parse().unwrap()),
        defaults: o.as_object().unwrap().keys().all(|k| k == "when"),
        expect: v["expect"].as_str().unwrap().into(),
    };
    (v["fn"].as_str().unwrap().into(), row)
}

fn format_or(r: &Row, default: &str) -> String {
    r.format.as_deref().unwrap_or(default).into()
}

fn naturalsize(r: &Row) -> String {
    let options = h::NaturalSizeOptions {
        binary: r.binary,
        gnu: r.gnu,
        format: format_or(r, "%.1f"),
    };
    h::naturalsize(r.input.number(), &options).unwrap()
}

fn intcomma(r: &Row) -> String {
    h::intcomma(r.input.number(), r.digits)
}

fn intword(r: &Row) -> String {
    let options = h::IntWordOptions {
        format: format_or(r, "%.1f"),
    };
    h::intword(r.input.number(), &options).unwrap()
}

fn ordinal(r: &Row) -> String {
    h::ordinal(r.input.number(), &h::OrdinalOptions { gender: r.gender })
}

fn naturaldelta(r: &Row) -> String {
    let options = h::NaturalDeltaOptions {
        months: r.months,
        minimum_unit: r.minimum_unit,
    };
    h::naturaldelta(r.input.delta(), &options).unwrap()
}

fn naturaltime(r: &Row) -> String {
    let options = h::NaturalTimeOptions {
        future: r.future,
        months: r.months,
        minimum_unit: r.minimum_unit,
        when: r.when,
        ..Default::default()
    };
    h::naturaltime(r.input.time(), &options).unwrap()
}

fn precisedelta(r: &Row) -> String {
    // `now: None` reads the system clock in every call, as humanize does.
    let options = h::PreciseDeltaOptions {
        minimum_unit: r.minimum_unit,
        suppress: r.suppress.clone(),
        format: format_or(r, "%0.2f"),
        now: None,
    };
    h::precisedelta(r.input.delta(), &options).unwrap()
}

fn natural_list(r: &Row) -> String {
    match &r.input {
        Input::Strs(items) => h::natural_list(items),
        Input::Ints(items) => h::natural_list(items),
        _ => unreachable!(),
    }
}

fn fractional(r: &Row) -> String {
    h::fractional(r.input.number())
}

fn metric(r: &Row) -> String {
    let options = h::MetricOptions {
        unit: r.unit.as_deref().unwrap_or("").into(),
        precision: r.digits.unwrap_or(3),
    };
    h::metric(r.input.number(), &options).unwrap()
}

/// Nanoseconds per call: 0.2 s of warm-up, then the fastest of 25 rounds of about 20 ms.
fn measure(rows: &[&Row], f: impl Fn(&Row) -> String) -> f64 {
    let pass = || {
        for r in rows {
            black_box(f(black_box(r)));
        }
    };
    let (mut passes, start) = (0u32, Instant::now());
    while start.elapsed() < WARM_UP {
        pass();
        passes += 1;
    }
    let one = start.elapsed().as_secs_f64() / f64::from(passes);
    let n = (ROUND.as_secs_f64() / one).round().max(1.0) as u64;
    let mut best = f64::INFINITY;
    for _ in 0..ROUNDS {
        let start = Instant::now();
        for _ in 0..n {
            pass();
        }
        best = best.min(start.elapsed().as_secs_f64());
    }
    best * 1e9 / (n as f64 * rows.len() as f64)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let text = std::fs::read_to_string(&args[1]).unwrap();
    let rows: Vec<(String, Row)> = text
        .lines()
        .map(|l| read(&serde_json::from_str(l).unwrap()))
        .collect();
    let (mut times, mut inputs) = (json!({}), json!({}));
    for which in ["all", "defaults"] {
        for name in NAMES {
            let picked: Vec<&Row> = rows
                .iter()
                .filter(|(n, r)| n == name && (which == "all" || r.defaults))
                .map(|(_, r)| r)
                .collect();
            macro_rules! run {
                ($($f:ident),*) => {
                    match name {
                        $(stringify!($f) => {
                            for r in &picked {
                                assert_eq!($f(r), r.expect, "{name}");
                            }
                            measure(&picked, $f)
                        })*
                        _ => unreachable!(),
                    }
                };
            }
            let ns = run!(
                naturalsize,
                intcomma,
                intword,
                ordinal,
                naturaldelta,
                naturaltime,
                precisedelta,
                natural_list,
                fractional,
                metric
            );
            times[which][name] = json!((ns * 100.0).round() / 100.0);
            inputs[which][name] = json!(picked.len());
        }
    }
    let out = json!({"side": "rust", "ns_per_call": times, "inputs": inputs});
    std::fs::write(&args[2], format!("{out:#}\n")).unwrap();
}
