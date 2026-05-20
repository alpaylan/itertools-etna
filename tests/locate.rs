//! Fault-localization integration tests for itertools.

#![cfg(feature = "etna")]

use std::fmt;

use crabcheck::quickcheck::{Arbitrary, Mutate};
use itertools::etna::{
    property_combinations_general, property_cwr_size_hint_general, property_kmerge_sorted,
    property_merge_join_size_hint_overflow, PropertyResult,
};
use rand_etna::Rng;

#[derive(Clone)]
struct MergeJoinInput {
    a_upper: usize,
    b_upper: usize,
}

impl fmt::Debug for MergeJoinInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "a_upper={} b_upper={}", self.a_upper, self.b_upper)
    }
}

#[derive(Clone)]
struct CombinationsZeroInput {
    pool: Vec<u32>,
    k_byte: u8,
}

impl fmt::Debug for CombinationsZeroInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "pool={:?} k_byte={}", self.pool, self.k_byte)
    }
}

#[derive(Clone)]
struct CwrOverflowInput {
    n_choice: u8,
    k_byte: u8,
}

impl fmt::Debug for CwrOverflowInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "n_choice={} k_byte={}", self.n_choice, self.k_byte)
    }
}

#[derive(Clone)]
struct KmergeInput {
    inputs: Vec<Vec<i32>>,
}

impl fmt::Debug for KmergeInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "inputs={:?}", self.inputs)
    }
}

impl<R: Rng> Arbitrary<R> for MergeJoinInput {
    fn generate(rng: &mut R, _n: usize) -> Self {
        let a_hi = rng.random::<u32>() as u64;
        let a_lo = rng.random::<u32>() as u64;
        let b_hi = rng.random::<u32>() as u64;
        let b_lo = rng.random::<u32>() as u64;
        MergeJoinInput {
            a_upper: ((a_hi << 32) | a_lo) as usize,
            b_upper: ((b_hi << 32) | b_lo) as usize,
        }
    }
}

impl<R: Rng> Arbitrary<R> for CombinationsZeroInput {
    fn generate(rng: &mut R, _n: usize) -> Self {
        let n: usize = (rng.random::<u32>() as usize) % 13;
        let pool: Vec<u32> = (0..n).map(|i| i as u32).collect();
        CombinationsZeroInput {
            pool,
            k_byte: rng.random::<u8>(),
        }
    }
}

impl<R: Rng> Arbitrary<R> for CwrOverflowInput {
    fn generate(rng: &mut R, _n: usize) -> Self {
        CwrOverflowInput {
            n_choice: rng.random::<u8>(),
            k_byte: rng.random::<u8>(),
        }
    }
}

fn cc_gen_small_vec_i32<R: Rng>(rng: &mut R) -> Vec<i32> {
    let n: usize = ((rng.random::<u32>() as usize) % 8) + 1;
    let mut v: Vec<i32> = (0..n).map(|_| (rng.random::<i32>()) % 200).collect();
    v.sort();
    v
}

impl<R: Rng> Arbitrary<R> for KmergeInput {
    fn generate(rng: &mut R, _n: usize) -> Self {
        let n: usize = ((rng.random::<u32>() as usize) % 5) + 2;
        KmergeInput {
            inputs: (0..n).map(|_| cc_gen_small_vec_i32(rng)).collect(),
        }
    }
}

impl<R: Rng> Mutate<R> for MergeJoinInput {
    fn mutate(&self, rng: &mut R, _n: usize) -> Self {
        let mut out = self.clone();
        let bit = rng.random_range(0u32..(usize::BITS));
        let mask = 1usize << bit;
        if rng.random_bool(0.5) {
            out.a_upper ^= mask;
        } else {
            out.b_upper ^= mask;
        }
        out
    }
}

impl<R: Rng> Mutate<R> for CombinationsZeroInput {
    fn mutate(&self, rng: &mut R, _n: usize) -> Self {
        let mut out = self.clone();
        if rng.random_bool(0.5) {
            let bit = rng.random_range(0u32..8);
            out.k_byte ^= 1u8 << bit;
        } else if !out.pool.is_empty() && rng.random_bool(0.5) {
            out.pool.pop();
        } else {
            let next = out.pool.len() as u32;
            out.pool.push(next);
        }
        out
    }
}

impl<R: Rng> Mutate<R> for CwrOverflowInput {
    fn mutate(&self, rng: &mut R, _n: usize) -> Self {
        let mut out = self.clone();
        if rng.random_bool(0.5) {
            let bit = rng.random_range(0u32..8);
            out.n_choice ^= 1u8 << bit;
        } else {
            let bit = rng.random_range(0u32..8);
            out.k_byte ^= 1u8 << bit;
        }
        out
    }
}

impl<R: Rng> Mutate<R> for KmergeInput {
    fn mutate(&self, rng: &mut R, _n: usize) -> Self {
        if self.inputs.is_empty() {
            return KmergeInput {
                inputs: vec![cc_gen_small_vec_i32(rng)],
            };
        }
        let mut out = self.clone();
        let which = rng.random_range(0..out.inputs.len());
        let sub = &mut out.inputs[which];
        if sub.is_empty() {
            sub.push((rng.random::<i32>()) % 200);
        } else {
            let i = rng.random_range(0..sub.len());
            let delta: i32 = (rng.random_range(1..=5i32)) * if rng.random_bool(0.5) { 1 } else { -1 };
            sub[i] = sub[i].saturating_add(delta);
            sub.sort();
        }
        out
    }
}

fn to_opt(r: PropertyResult) -> Option<bool> {
    match r {
        PropertyResult::Pass => Some(true),
        PropertyResult::Fail(_) => Some(false),
        PropertyResult::Discard => None,
    }
}

fn prop_merge_join_size_hint_overflow(i: MergeJoinInput) -> Option<bool> {
    to_opt(property_merge_join_size_hint_overflow(i.a_upper, i.b_upper))
}

fn prop_combinations_zero(i: CombinationsZeroInput) -> Option<bool> {
    to_opt(property_combinations_general(i.pool, i.k_byte))
}

fn prop_cwr_size_hint_overflow(i: CwrOverflowInput) -> Option<bool> {
    to_opt(property_cwr_size_hint_general(i.n_choice, i.k_byte))
}

fn prop_kmerge_sorted(i: KmergeInput) -> Option<bool> {
    to_opt(property_kmerge_sorted(i.inputs))
}

// Manual JSON emitter (we don't depend on serde_json in dev-deps).
fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn json_f64(x: f64) -> String {
    if x.is_finite() {
        format!("{}", x)
    } else {
        "null".to_string()
    }
}

fn emit_locate_json(r: &crabcheck::profiling::LocateResult) {
    use crabcheck::quickcheck::ResultStatus;
    let status = match &r.run.status {
        ResultStatus::Failed { .. } => "Failed",
        ResultStatus::Finished => "Finished",
        ResultStatus::GaveUp => "GaveUp",
        ResultStatus::TimedOut => "TimedOut",
        ResultStatus::Aborted { .. } => "Aborted",
    };
    let top = if let Some(s) = r.top() {
        format!(
            "{{\"rank\":{},\"file\":{},\"function\":{},\"start_line\":{},\"end_line\":{},\"ochiai\":{},\"delta\":{},\"panic_overlap\":{},\"confidence\":{},\"confidence_rule\":{}}}",
            s.rank,
            json_escape(&s.region.file),
            json_escape(&s.region.function),
            s.region.start_line,
            s.region.end_line,
            json_f64(s.region.suspiciousness.ochiai as f64),
            json_f64(s.region.delta as f64),
            s.panic_overlap,
            json_escape(&format!("{}", s.confidence)),
            json_escape(s.confidence_rule),
        )
    } else {
        "null".to_string()
    };
    let top_5_items: Vec<String> = r
        .suspects
        .iter()
        .take(5)
        .map(|s| {
            format!(
                "{{\"rank\":{},\"file\":{},\"function\":{},\"start_line\":{},\"end_line\":{},\"confidence\":{},\"confidence_rule\":{},\"panic_overlap\":{}}}",
                s.rank,
                json_escape(&s.region.file),
                json_escape(&s.region.function),
                s.region.start_line,
                s.region.end_line,
                json_escape(&format!("{}", s.confidence)),
                json_escape(s.confidence_rule),
                s.panic_overlap,
            )
        })
        .collect();
    let top_5 = format!("[{}]", top_5_items.join(","));
    let diag_items: Vec<String> = r.diagnostics.iter().map(|d| json_escape(d.tag())).collect();
    let diags = format!("[{}]", diag_items.join(","));
    let out = format!(
        "{{\"status\":{},\"passed\":{},\"discarded\":{},\"n_panics\":{},\"n_suspects\":{},\"top\":{},\"top_5\":{},\"diagnostics\":{}}}",
        json_escape(status),
        r.run.passed,
        r.run.discarded,
        r.n_panics,
        r.suspects.len(),
        top,
        top_5,
        diags,
    );
    println!("@@LOCATE@@ {}", out);
}

#[test]
fn locate_merge_join_size_hint_overflow() {
    let report = crabcheck::quickcheck_with_locate!(prop_merge_join_size_hint_overflow, "itertools");
    eprintln!("{report}");
    emit_locate_json(&report);
}

#[test]
fn locate_combinations_zero() {
    let report = crabcheck::quickcheck_with_locate!(prop_combinations_zero, "itertools");
    eprintln!("{report}");
    emit_locate_json(&report);
}

#[test]
fn locate_cwr_size_hint_overflow() {
    let report = crabcheck::quickcheck_with_locate!(prop_cwr_size_hint_overflow, "itertools");
    eprintln!("{report}");
    emit_locate_json(&report);
}

#[test]
fn locate_kmerge_sorted() {
    let report = crabcheck::quickcheck_with_locate!(prop_kmerge_sorted, "itertools");
    eprintln!("{report}");
    emit_locate_json(&report);
}
