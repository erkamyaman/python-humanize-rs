//! Replays every case recorded from humanize against the Rust crate, without Python.
//!
//! `cases/cases.jsonl.gz` holds one call per line: the function, its arguments (`args`, and
//! `kwargs` for keyword arguments), and what humanize returned (`ok`) or raised (`error`, as
//! `"Class: message"`, the class without its module). A case listed in
//! `cases/known-diffs.jsonl` may differ; every other case must match exactly.
//!
//! `CASES_FN=intword,naturaltime` limits the run to those functions; `CASES_SHOW=20` prints more
//! mismatches per function.

use std::collections::{BTreeMap, HashSet};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;

use python_humanize_verify::dispatch;
use serde_json::Value;

fn cases_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../cases")
}

fn read_lines(name: &str) -> Vec<String> {
    let path = cases_dir().join(name);
    let file = std::fs::File::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    if name.ends_with(".gz") {
        BufReader::new(flate2::read::GzDecoder::new(file))
            .lines()
            .map(Result::unwrap)
            .collect()
    } else {
        BufReader::new(file).lines().map(Result::unwrap).collect()
    }
}

fn key(case: &Value) -> String {
    serde_json::to_string(&serde_json::json!({
        "fn": case["fn"],
        "args": case["args"],
        "kwargs": case.get("kwargs").cloned().unwrap_or(Value::Null),
    }))
    .unwrap()
}

#[test]
fn every_recorded_case_matches() {
    let only: Option<HashSet<String>> = std::env::var("CASES_FN")
        .ok()
        .map(|s| s.split(',').map(str::to_string).collect());
    let show: usize = std::env::var("CASES_SHOW")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(5);
    let known: HashSet<String> = if cases_dir().join("known-diffs.jsonl").exists() {
        read_lines("known-diffs.jsonl")
            .iter()
            .map(|l| key(&serde_json::from_str(l).unwrap()))
            .collect()
    } else {
        HashSet::new()
    };

    let mut total = 0usize;
    let mut matched = 0usize;
    let mut known_hit = 0usize;
    let mut failures: BTreeMap<String, (usize, Vec<String>)> = BTreeMap::new();
    let empty = serde_json::Map::new();
    for line in read_lines("cases.jsonl.gz") {
        let case: Value = serde_json::from_str(&line).unwrap();
        let name = case["fn"].as_str().unwrap().to_string();
        if only.as_ref().is_some_and(|o| !o.contains(&name)) {
            continue;
        }
        total += 1;
        let args = case["args"].as_array().cloned().unwrap_or_default();
        let kwargs = case
            .get("kwargs")
            .and_then(Value::as_object)
            .unwrap_or(&empty);
        let got = std::panic::catch_unwind(|| dispatch::call(&name, &args, kwargs))
            .unwrap_or_else(|p| {
                let msg = p
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_default();
                Some(Err(format!("panic: {msg}")))
            })
            .unwrap_or_else(|| Err(format!("unknown function {name}")));
        let ok = match (&got, case.get("ok"), case.get("error")) {
            (Ok(v), Some(want), None) => v == want,
            (Err(e), None, Some(want)) => {
                want.as_str() == Some(e.strip_prefix("decimal.").unwrap_or(e))
            }
            _ => false,
        };
        if ok {
            matched += 1;
            continue;
        }
        if known.contains(&key(&case)) {
            known_hit += 1;
            continue;
        }
        let entry = failures.entry(name).or_default();
        entry.0 += 1;
        if entry.1.len() < show {
            let want = case
                .get("ok")
                .map(|v| format!("ok {v}"))
                .unwrap_or_else(|| format!("error {}", case["error"]));
            entry.1.push(format!(
                "    args {} {}\n      want {want}\n      got  {got:?}",
                serde_json::to_string(&case["args"]).unwrap(),
                case.get("kwargs")
                    .map(|k| k.to_string())
                    .unwrap_or_default(),
            ));
        }
    }
    let failed: usize = failures.values().map(|f| f.0).sum();
    println!("{matched}/{total} cases match, {known_hit} known differences, {failed} mismatches");
    for (name, (count, examples)) in &failures {
        println!("  {name}: {count} mismatches");
        for e in examples {
            println!("{e}");
        }
    }
    assert!(total > 0, "no cases selected");
    assert_eq!(failed, 0, "{failed} of {total} cases differ from humanize");
}
