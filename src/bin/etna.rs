// ETNA workload runner for itertools.
//
// Usage: cargo run --release --bin etna -- <tool> <property>
//   tool:     etna | proptest | quickcheck | crabcheck | hegel
//   property: MergeJoinSizeHintOverflow | CombinationsZero
//             | CwrSizeHintOverflow | KmergeSorted | All
//
// Every invocation prints exactly one JSON line to stdout and exits 0
// (except argv parsing, which exits 2).

use crabcheck::quickcheck as crabcheck_qc;
use crabcheck::quickcheck::Arbitrary as CcArbitrary;
use hegel::{generators as hgen, HealthCheck, Hegel, Settings as HegelSettings, TestCase};
use itertools::etna::{
    property_combinations_general, property_cwr_size_hint_general, property_kmerge_sorted,
    property_merge_join_size_hint_overflow, PropertyResult,
};
use proptest::prelude::*;
use proptest::test_runner::{Config as ProptestConfig, TestCaseError, TestError};
use quickcheck_etna::{Arbitrary as QcArbitrary, Gen, QuickCheck, ResultStatus, TestResult};
use rand_etna::Rng;

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Default, Clone, Copy)]
struct Metrics {
    inputs: u64,
    elapsed_us: u128,
}

impl Metrics {
    fn combine(self, other: Metrics) -> Metrics {
        Metrics {
            inputs: self.inputs + other.inputs,
            elapsed_us: self.elapsed_us + other.elapsed_us,
        }
    }
}

type Outcome = (Result<(), String>, Metrics);

fn to_err(r: PropertyResult) -> Result<(), String> {
    match r {
        PropertyResult::Pass | PropertyResult::Discard => Ok(()),
        PropertyResult::Fail(m) => Err(m),
    }
}

const ALL_PROPERTIES: &[&str] = &[
    "MergeJoinSizeHintOverflow",
    "CombinationsZero",
    "CwrSizeHintOverflow",
    "KmergeSorted",
];

fn cases_budget() -> u64 {
    std::env::var("ETNA_CASES")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(200)
}

fn run_all<F: FnMut(&str) -> Outcome>(mut f: F) -> Outcome {
    let mut total = Metrics::default();
    for p in ALL_PROPERTIES {
        let (r, m) = f(p);
        total = total.combine(m);
        if let Err(e) = r {
            return (Err(e), total);
        }
    }
    (Ok(()), total)
}

// ============================================================================
// Input wrappers
// ============================================================================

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

impl fmt::Display for MergeJoinInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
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

impl fmt::Display for CombinationsZeroInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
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

impl fmt::Display for CwrOverflowInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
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

impl fmt::Display for KmergeInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
    }
}

// ============================================================================
// Canonical witness inputs — used by `tool=etna`. Must match witness tests
// in tests/etna_witnesses.rs.
// ============================================================================

fn canonical_merge_join() -> MergeJoinInput {
    MergeJoinInput {
        a_upper: usize::MAX,
        b_upper: usize::MAX,
    }
}

fn canonical_combinations_zero() -> CombinationsZeroInput {
    // pool=0..5 with k_byte=0 selects k=0, the bug-trigger for
    // `combinations_zero_empty_13aa10e_1` (k=0 with non-empty pool).
    CombinationsZeroInput {
        pool: (0..5u32).collect(),
        k_byte: 0,
    }
}

fn canonical_cwr_overflow() -> CwrOverflowInput {
    // n_choice=6 selects pool with reported upper hint of usize::MAX;
    // k_byte=2 selects k=2 — the bug-trigger pair for
    // `cwr_remaining_overflow_c13ee58_1`.
    CwrOverflowInput {
        n_choice: 6,
        k_byte: 2,
    }
}

fn canonical_kmerge() -> KmergeInput {
    KmergeInput {
        inputs: vec![
            vec![3, 4, 5, 6, 7, 8, 9],
            vec![2, 4, 6, 8],
            vec![1, 5, 9],
            vec![0, 10],
        ],
    }
}

fn check_merge_join_size_hint_overflow() -> Result<(), String> {
    let v = canonical_merge_join();
    to_err(property_merge_join_size_hint_overflow(v.a_upper, v.b_upper))
}

fn check_combinations_zero() -> Result<(), String> {
    let v = canonical_combinations_zero();
    to_err(property_combinations_general(v.pool, v.k_byte))
}

fn check_cwr_size_hint_overflow() -> Result<(), String> {
    let v = canonical_cwr_overflow();
    to_err(property_cwr_size_hint_general(v.n_choice, v.k_byte))
}

fn check_kmerge_sorted() -> Result<(), String> {
    let v = canonical_kmerge();
    to_err(property_kmerge_sorted(v.inputs))
}

fn run_etna_property(property: &str) -> Outcome {
    if property == "All" {
        return run_all(run_etna_property);
    }
    let t0 = Instant::now();
    let result = match property {
        "MergeJoinSizeHintOverflow" => check_merge_join_size_hint_overflow(),
        "CombinationsZero" => check_combinations_zero(),
        "CwrSizeHintOverflow" => check_cwr_size_hint_overflow(),
        "KmergeSorted" => check_kmerge_sorted(),
        _ => {
            return (
                Err(format!("Unknown property for etna: {property}")),
                Metrics::default(),
            );
        }
    };
    (
        result,
        Metrics {
            inputs: 1,
            elapsed_us: t0.elapsed().as_micros(),
        },
    )
}

// ============================================================================
// quickcheck Arbitrary
// ============================================================================

impl QcArbitrary for MergeJoinInput {
    fn arbitrary(g: &mut Gen) -> Self {
        MergeJoinInput {
            a_upper: <usize as QcArbitrary>::arbitrary(g),
            b_upper: <usize as QcArbitrary>::arbitrary(g),
        }
    }
}

impl QcArbitrary for CombinationsZeroInput {
    fn arbitrary(g: &mut Gen) -> Self {
        // Library-faithful Vec<u32> of varied length 0..=12; the property
        // tests `combinations(k)` for k chosen from k_byte. The bug
        // (`combinations_zero_empty_13aa10e_1`) surfaces when k == 0
        // and pool is non-empty.
        let n: usize = <usize as QcArbitrary>::arbitrary(g) % 13;
        let pool: Vec<u32> = (0..n).map(|i| i as u32).collect();
        CombinationsZeroInput {
            pool,
            k_byte: <u8 as QcArbitrary>::arbitrary(g),
        }
    }
}

impl QcArbitrary for CwrOverflowInput {
    fn arbitrary(g: &mut Gen) -> Self {
        // n_choice and k_byte are u8; the property maps n_choice to
        // a varied pool size including small/medium/usize::MAX. Bug
        // (`cwr_remaining_overflow_c13ee58_1`) surfaces when the pool's
        // reported upper hint is huge and k >= 2.
        CwrOverflowInput {
            n_choice: <u8 as QcArbitrary>::arbitrary(g),
            k_byte: <u8 as QcArbitrary>::arbitrary(g),
        }
    }
}

fn qc_gen_small_vec_i32(g: &mut Gen) -> Vec<i32> {
    // Bounded to small slices to keep kmerge fast but large enough to
    // exercise heap construction beyond 2 inputs.
    let n: usize = (<usize as QcArbitrary>::arbitrary(g) % 8) + 1;
    let mut v: Vec<i32> = (0..n)
        .map(|_| <i32 as QcArbitrary>::arbitrary(g) % 200)
        .collect();
    v.sort();
    v
}

impl QcArbitrary for KmergeInput {
    fn arbitrary(g: &mut Gen) -> Self {
        // 2..=6 inputs; heapify bug needs >= 4 lists to manifest reliably.
        let n: usize = (<usize as QcArbitrary>::arbitrary(g) % 5) + 2;
        KmergeInput {
            inputs: (0..n).map(|_| qc_gen_small_vec_i32(g)).collect(),
        }
    }
}

// ============================================================================
// crabcheck Arbitrary
// ============================================================================

impl<R: Rng> CcArbitrary<R> for MergeJoinInput {
    fn generate(rng: &mut R, _n: usize) -> Self {
        // Generate via two u32 halves to cover the full usize range.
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

impl<R: Rng> CcArbitrary<R> for CombinationsZeroInput {
    fn generate(rng: &mut R, _n: usize) -> Self {
        let n: usize = (rng.random::<u32>() as usize) % 13;
        let pool: Vec<u32> = (0..n).map(|i| i as u32).collect();
        CombinationsZeroInput {
            pool,
            k_byte: rng.random::<u8>(),
        }
    }
}

impl<R: Rng> CcArbitrary<R> for CwrOverflowInput {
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

impl<R: Rng> CcArbitrary<R> for KmergeInput {
    fn generate(rng: &mut R, _n: usize) -> Self {
        let n: usize = ((rng.random::<u32>() as usize) % 5) + 2;
        KmergeInput {
            inputs: (0..n).map(|_| cc_gen_small_vec_i32(rng)).collect(),
        }
    }
}

// ============================================================================
// proptest strategies
// ============================================================================

fn merge_join_strategy() -> BoxedStrategy<MergeJoinInput> {
    (any::<usize>(), any::<usize>())
        .prop_map(|(a_upper, b_upper)| MergeJoinInput { a_upper, b_upper })
        .boxed()
}

fn combinations_zero_strategy() -> BoxedStrategy<CombinationsZeroInput> {
    // Pool is a Vec<u32> of varied length 0..=12 (library-faithful);
    // k_byte selects k via the property's modular mapping.
    (proptest::collection::vec(any::<u32>(), 0..13usize), any::<u8>())
        .prop_map(|(pool, k_byte)| CombinationsZeroInput { pool, k_byte })
        .boxed()
}

fn cwr_overflow_strategy() -> BoxedStrategy<CwrOverflowInput> {
    (any::<u8>(), any::<u8>())
        .prop_map(|(n_choice, k_byte)| CwrOverflowInput { n_choice, k_byte })
        .boxed()
}

fn kmerge_strategy() -> BoxedStrategy<KmergeInput> {
    proptest::collection::vec(
        proptest::collection::vec(any::<i32>().prop_map(|v| v % 200), 1..8usize),
        2..7usize,
    )
    .prop_map(|mut inputs| {
        for v in &mut inputs {
            v.sort();
        }
        KmergeInput { inputs }
    })
    .boxed()
}

// ============================================================================
// proptest adapter
// ============================================================================

fn run_proptest_property(property: &str) -> Outcome {
    if property == "All" {
        return run_all(run_proptest_property);
    }
    let counter = Arc::new(AtomicU64::new(0));
    let t0 = Instant::now();
    let cfg = proptest::test_runner::Config {
        cases: cases_budget().min(u32::MAX as u64) as u32,
        max_shrink_iters: 32,
        failure_persistence: None,
        ..ProptestConfig::default()
    };
    let mut runner = proptest::test_runner::TestRunner::new(cfg);
    let c = counter.clone();
    let result: Result<(), String> = match property {
        "MergeJoinSizeHintOverflow" => runner
            .run(&merge_join_strategy(), move |v| {
                c.fetch_add(1, Ordering::Relaxed);
                let cex = format!("({:?})", v);
                let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    property_merge_join_size_hint_overflow(v.a_upper, v.b_upper)
                }));
                match out {
                    Ok(PropertyResult::Pass) | Ok(PropertyResult::Discard) => Ok(()),
                    Ok(PropertyResult::Fail(_)) | Err(_) => Err(TestCaseError::fail(cex)),
                }
            })
            .map_err(|e| match e {
                TestError::Fail(reason, _) => reason.to_string(),
                other => other.to_string(),
            }),
        "CombinationsZero" => runner
            .run(&combinations_zero_strategy(), move |v| {
                c.fetch_add(1, Ordering::Relaxed);
                let cex = format!("({:?})", v);
                let pool = v.pool.clone();
                let k_byte = v.k_byte;
                let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    property_combinations_general(pool, k_byte)
                }));
                match out {
                    Ok(PropertyResult::Pass) | Ok(PropertyResult::Discard) => Ok(()),
                    Ok(PropertyResult::Fail(_)) | Err(_) => Err(TestCaseError::fail(cex)),
                }
            })
            .map_err(|e| match e {
                TestError::Fail(reason, _) => reason.to_string(),
                other => other.to_string(),
            }),
        "CwrSizeHintOverflow" => runner
            .run(&cwr_overflow_strategy(), move |v| {
                c.fetch_add(1, Ordering::Relaxed);
                let cex = format!("({:?})", v);
                let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    property_cwr_size_hint_general(v.n_choice, v.k_byte)
                }));
                match out {
                    Ok(PropertyResult::Pass) | Ok(PropertyResult::Discard) => Ok(()),
                    Ok(PropertyResult::Fail(_)) | Err(_) => Err(TestCaseError::fail(cex)),
                }
            })
            .map_err(|e| match e {
                TestError::Fail(reason, _) => reason.to_string(),
                other => other.to_string(),
            }),
        "KmergeSorted" => runner
            .run(&kmerge_strategy(), move |v| {
                c.fetch_add(1, Ordering::Relaxed);
                let cex = format!("({:?})", v);
                let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    property_kmerge_sorted(v.inputs.clone())
                }));
                match out {
                    Ok(PropertyResult::Pass) | Ok(PropertyResult::Discard) => Ok(()),
                    Ok(PropertyResult::Fail(_)) | Err(_) => Err(TestCaseError::fail(cex)),
                }
            })
            .map_err(|e| match e {
                TestError::Fail(reason, _) => reason.to_string(),
                other => other.to_string(),
            }),
        _ => {
            return (
                Err(format!("Unknown property for proptest: {property}")),
                Metrics::default(),
            );
        }
    };
    let elapsed_us = t0.elapsed().as_micros();
    let inputs = counter.load(Ordering::Relaxed);
    (result, Metrics { inputs, elapsed_us })
}

// ============================================================================
// quickcheck adapter (fork with `etna` feature — fn-pointer API)
// ============================================================================

static QC_COUNTER: AtomicU64 = AtomicU64::new(0);

fn qc_merge_join(v: MergeJoinInput) -> TestResult {
    QC_COUNTER.fetch_add(1, Ordering::Relaxed);
    let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        property_merge_join_size_hint_overflow(v.a_upper, v.b_upper)
    }));
    match out {
        Ok(PropertyResult::Pass) => TestResult::passed(),
        Ok(PropertyResult::Discard) => TestResult::discard(),
        Ok(PropertyResult::Fail(_)) | Err(_) => TestResult::failed(),
    }
}

fn qc_combinations_zero(v: CombinationsZeroInput) -> TestResult {
    QC_COUNTER.fetch_add(1, Ordering::Relaxed);
    let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        property_combinations_general(v.pool, v.k_byte)
    }));
    match out {
        Ok(PropertyResult::Pass) => TestResult::passed(),
        Ok(PropertyResult::Discard) => TestResult::discard(),
        Ok(PropertyResult::Fail(_)) | Err(_) => TestResult::failed(),
    }
}

fn qc_cwr_overflow(v: CwrOverflowInput) -> TestResult {
    QC_COUNTER.fetch_add(1, Ordering::Relaxed);
    let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        property_cwr_size_hint_general(v.n_choice, v.k_byte)
    }));
    match out {
        Ok(PropertyResult::Pass) => TestResult::passed(),
        Ok(PropertyResult::Discard) => TestResult::discard(),
        Ok(PropertyResult::Fail(_)) | Err(_) => TestResult::failed(),
    }
}

fn qc_kmerge(v: KmergeInput) -> TestResult {
    QC_COUNTER.fetch_add(1, Ordering::Relaxed);
    let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        property_kmerge_sorted(v.inputs)
    }));
    match out {
        Ok(PropertyResult::Pass) => TestResult::passed(),
        Ok(PropertyResult::Discard) => TestResult::discard(),
        Ok(PropertyResult::Fail(_)) | Err(_) => TestResult::failed(),
    }
}

fn run_quickcheck_property(property: &str) -> Outcome {
    if property == "All" {
        return run_all(run_quickcheck_property);
    }
    QC_COUNTER.store(0, Ordering::Relaxed);
    let t0 = Instant::now();
    let budget = cases_budget();
    let mut qc = QuickCheck::new()
        .tests(budget)
        .max_tests(budget.saturating_mul(4))
        .max_time(Duration::from_secs(86_400));
    let result = match property {
        "MergeJoinSizeHintOverflow" => {
            qc.quicktest(qc_merge_join as fn(MergeJoinInput) -> TestResult)
        }
        "CombinationsZero" => {
            qc.quicktest(qc_combinations_zero as fn(CombinationsZeroInput) -> TestResult)
        }
        "CwrSizeHintOverflow" => {
            qc.quicktest(qc_cwr_overflow as fn(CwrOverflowInput) -> TestResult)
        }
        "KmergeSorted" => qc.quicktest(qc_kmerge as fn(KmergeInput) -> TestResult),
        _ => {
            return (
                Err(format!("Unknown property for quickcheck: {property}")),
                Metrics::default(),
            );
        }
    };
    let elapsed_us = t0.elapsed().as_micros();
    let inputs = QC_COUNTER.load(Ordering::Relaxed);
    let status = match result.status {
        ResultStatus::Finished => Ok(()),
        ResultStatus::Failed { arguments } => Err(format!("({})", arguments.join(" "))),
        ResultStatus::Aborted { err } => Err(format!("quickcheck aborted: {err:?}")),
        ResultStatus::TimedOut => Err("quickcheck timed out".to_string()),
        ResultStatus::GaveUp => Err(format!(
            "quickcheck gave up after {} tests",
            result.n_tests_passed
        )),
    };
    (status, Metrics { inputs, elapsed_us })
}

// ============================================================================
// crabcheck adapter (fn-pointer API)
// ============================================================================

static CC_COUNTER: AtomicU64 = AtomicU64::new(0);

fn cc_merge_join(v: MergeJoinInput) -> Option<bool> {
    CC_COUNTER.fetch_add(1, Ordering::Relaxed);
    match property_merge_join_size_hint_overflow(v.a_upper, v.b_upper) {
        PropertyResult::Pass => Some(true),
        PropertyResult::Fail(_) => Some(false),
        PropertyResult::Discard => None,
    }
}

fn cc_combinations_zero(v: CombinationsZeroInput) -> Option<bool> {
    CC_COUNTER.fetch_add(1, Ordering::Relaxed);
    match property_combinations_general(v.pool, v.k_byte) {
        PropertyResult::Pass => Some(true),
        PropertyResult::Fail(_) => Some(false),
        PropertyResult::Discard => None,
    }
}

fn cc_cwr_overflow(v: CwrOverflowInput) -> Option<bool> {
    CC_COUNTER.fetch_add(1, Ordering::Relaxed);
    match property_cwr_size_hint_general(v.n_choice, v.k_byte) {
        PropertyResult::Pass => Some(true),
        PropertyResult::Fail(_) => Some(false),
        PropertyResult::Discard => None,
    }
}

fn cc_kmerge(v: KmergeInput) -> Option<bool> {
    CC_COUNTER.fetch_add(1, Ordering::Relaxed);
    match property_kmerge_sorted(v.inputs) {
        PropertyResult::Pass => Some(true),
        PropertyResult::Fail(_) => Some(false),
        PropertyResult::Discard => None,
    }
}

fn run_crabcheck_property(property: &str) -> Outcome {
    if property == "All" {
        return run_all(run_crabcheck_property);
    }
    CC_COUNTER.store(0, Ordering::Relaxed);
    let t0 = Instant::now();
    let cc_config = crabcheck_qc::Config {
        tests: cases_budget(),
    };
    let result = match property {
        "MergeJoinSizeHintOverflow" => {
            crabcheck_qc::quickcheck_with_config(cc_config, cc_merge_join)
        }
        "CombinationsZero" => {
            crabcheck_qc::quickcheck_with_config(cc_config, cc_combinations_zero)
        }
        "CwrSizeHintOverflow" => {
            crabcheck_qc::quickcheck_with_config(cc_config, cc_cwr_overflow)
        }
        "KmergeSorted" => crabcheck_qc::quickcheck_with_config(cc_config, cc_kmerge),
        _ => {
            return (
                Err(format!("Unknown property for crabcheck: {property}")),
                Metrics::default(),
            );
        }
    };
    let elapsed_us = t0.elapsed().as_micros();
    let inputs = CC_COUNTER.load(Ordering::Relaxed);
    let status = match result.status {
        crabcheck_qc::ResultStatus::Finished => Ok(()),
        crabcheck_qc::ResultStatus::Failed { arguments } => {
            Err(format!("({})", arguments.join(" ")))
        }
        crabcheck_qc::ResultStatus::TimedOut => Err("crabcheck timed out".to_string()),
        crabcheck_qc::ResultStatus::GaveUp => Err(format!(
            "crabcheck gave up: passed={}, discarded={}",
            result.passed, result.discarded
        )),
        crabcheck_qc::ResultStatus::Aborted { error } => {
            Err(format!("crabcheck aborted: {error}"))
        }
    };
    (status, Metrics { inputs, elapsed_us })
}

// ============================================================================
// hegel adapter (real hegeltest 0.3.7 — panic-on-cex API)
// ============================================================================

static HG_COUNTER: AtomicU64 = AtomicU64::new(0);

fn hegel_settings() -> HegelSettings {
    HegelSettings::new()
        .test_cases(cases_budget())
        .suppress_health_check(HealthCheck::all())
}

fn hg_draw_usize(tc: &TestCase) -> usize {
    let hi = tc.draw(hgen::integers::<u32>().min_value(0).max_value(u32::MAX)) as u64;
    let lo = tc.draw(hgen::integers::<u32>().min_value(0).max_value(u32::MAX)) as u64;
    ((hi << 32) | lo) as usize
}

fn hg_draw_u8(tc: &TestCase) -> u8 {
    tc.draw(hgen::integers::<u32>().min_value(0).max_value(255)) as u8
}

fn hg_draw_i32(tc: &TestCase) -> i32 {
    tc.draw(hgen::integers::<i32>()
        .min_value(-200)
        .max_value(200))
}

fn hg_draw_sorted_vec_i32(tc: &TestCase) -> Vec<i32> {
    let n = tc.draw(hgen::integers::<u32>().min_value(1).max_value(7)) as usize;
    let mut v: Vec<i32> = (0..n).map(|_| hg_draw_i32(tc)).collect();
    v.sort();
    v
}

fn hg_draw_kmerge_inputs(tc: &TestCase) -> Vec<Vec<i32>> {
    let n = tc.draw(hgen::integers::<u32>().min_value(2).max_value(6)) as usize;
    (0..n).map(|_| hg_draw_sorted_vec_i32(tc)).collect()
}

fn hg_draw_pool_u32(tc: &TestCase) -> Vec<u32> {
    let n = tc.draw(hgen::integers::<u32>().min_value(0).max_value(12)) as usize;
    (0..n).map(|i| i as u32).collect()
}

fn run_hegel_property(property: &str) -> Outcome {
    if property == "All" {
        return run_all(run_hegel_property);
    }
    HG_COUNTER.store(0, Ordering::Relaxed);
    let t0 = Instant::now();
    let settings = hegel_settings();
    let run_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match property {
        "MergeJoinSizeHintOverflow" => {
            Hegel::new(|tc: TestCase| {
                HG_COUNTER.fetch_add(1, Ordering::Relaxed);
                let a_upper = hg_draw_usize(&tc);
                let b_upper = hg_draw_usize(&tc);
                let cex = format!("(a_upper={} b_upper={})", a_upper, b_upper);
                let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    property_merge_join_size_hint_overflow(a_upper, b_upper)
                }));
                match out {
                    Ok(PropertyResult::Pass) | Ok(PropertyResult::Discard) => {}
                    Ok(PropertyResult::Fail(_)) | Err(_) => panic!("{}", cex),
                }
            })
            .settings(settings.clone())
            .run();
        }
        "CombinationsZero" => {
            Hegel::new(|tc: TestCase| {
                HG_COUNTER.fetch_add(1, Ordering::Relaxed);
                let pool = hg_draw_pool_u32(&tc);
                let k_byte = hg_draw_u8(&tc);
                let cex = format!("(pool={:?} k_byte={})", pool, k_byte);
                let pool_for_call = pool.clone();
                let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    property_combinations_general(pool_for_call, k_byte)
                }));
                match out {
                    Ok(PropertyResult::Pass) | Ok(PropertyResult::Discard) => {}
                    Ok(PropertyResult::Fail(_)) | Err(_) => panic!("{}", cex),
                }
            })
            .settings(settings.clone())
            .run();
        }
        "CwrSizeHintOverflow" => {
            Hegel::new(|tc: TestCase| {
                HG_COUNTER.fetch_add(1, Ordering::Relaxed);
                let n_choice = hg_draw_u8(&tc);
                let k_byte = hg_draw_u8(&tc);
                let cex = format!("(n_choice={} k_byte={})", n_choice, k_byte);
                let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    property_cwr_size_hint_general(n_choice, k_byte)
                }));
                match out {
                    Ok(PropertyResult::Pass) | Ok(PropertyResult::Discard) => {}
                    Ok(PropertyResult::Fail(_)) | Err(_) => panic!("{}", cex),
                }
            })
            .settings(settings.clone())
            .run();
        }
        "KmergeSorted" => {
            Hegel::new(|tc: TestCase| {
                HG_COUNTER.fetch_add(1, Ordering::Relaxed);
                let inputs = hg_draw_kmerge_inputs(&tc);
                let cex = format!("(inputs={:?})", inputs);
                let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    property_kmerge_sorted(inputs.clone())
                }));
                match out {
                    Ok(PropertyResult::Pass) | Ok(PropertyResult::Discard) => {}
                    Ok(PropertyResult::Fail(_)) | Err(_) => panic!("{}", cex),
                }
            })
            .settings(settings.clone())
            .run();
        }
        _ => panic!("__unknown_property:{}", property),
    }));
    let elapsed_us = t0.elapsed().as_micros();
    let inputs = HG_COUNTER.load(Ordering::Relaxed);
    let metrics = Metrics { inputs, elapsed_us };
    let status = match run_result {
        Ok(()) => Ok(()),
        Err(e) => {
            let msg = if let Some(s) = e.downcast_ref::<String>() {
                s.clone()
            } else if let Some(s) = e.downcast_ref::<&str>() {
                s.to_string()
            } else {
                "hegel panicked with non-string payload".to_string()
            };
            if let Some(rest) = msg.strip_prefix("__unknown_property:") {
                return (
                    Err(format!("Unknown property for hegel: {rest}")),
                    Metrics::default(),
                );
            }
            Err(msg
                .strip_prefix("Property test failed: ")
                .unwrap_or(&msg)
                .to_string())
        }
    };
    (status, metrics)
}

// ============================================================================
// dispatch + main
// ============================================================================

fn run(tool: &str, property: &str) -> Outcome {
    match tool {
        "etna" => run_etna_property(property),
        "proptest" => run_proptest_property(property),
        "quickcheck" => run_quickcheck_property(property),
        "crabcheck" => run_crabcheck_property(property),
        "hegel" => run_hegel_property(property),
        _ => (Err(format!("Unknown tool: {tool}")), Metrics::default()),
    }
}

fn json_str(s: &str) -> String {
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

fn emit_json(
    tool: &str,
    property: &str,
    status: &str,
    metrics: Metrics,
    counterexample: Option<&str>,
    error: Option<&str>,
) {
    let cex = counterexample.map_or("null".to_string(), json_str);
    let err = error.map_or("null".to_string(), json_str);
    println!(
        "{{\"status\":{},\"tests\":{},\"discards\":0,\"time\":{},\"counterexample\":{},\"error\":{},\"tool\":{},\"property\":{}}}",
        json_str(status),
        metrics.inputs,
        json_str(&format!("{}us", metrics.elapsed_us)),
        cex,
        err,
        json_str(tool),
        json_str(property),
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("Usage: {} <tool> <property>", args[0]);
        eprintln!("Tools: etna | proptest | quickcheck | crabcheck | hegel");
        eprintln!(
            "Properties: MergeJoinSizeHintOverflow | CombinationsZero | CwrSizeHintOverflow | KmergeSorted | All"
        );
        std::process::exit(2);
    }
    let (tool, property) = (args[1].as_str(), args[2].as_str());

    let previous_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(tool, property)));
    std::panic::set_hook(previous_hook);

    let (result, metrics) = match caught {
        Ok(outcome) => outcome,
        Err(payload) => {
            let msg = if let Some(s) = payload.downcast_ref::<String>() {
                s.clone()
            } else if let Some(s) = payload.downcast_ref::<&str>() {
                s.to_string()
            } else {
                "panic with non-string payload".to_string()
            };
            emit_json(tool, property, "aborted", Metrics::default(), None, Some(&msg));
            return;
        }
    };

    match result {
        Ok(()) => emit_json(tool, property, "passed", metrics, None, None),
        Err(e) => emit_json(tool, property, "failed", metrics, Some(&e), None),
    }
}
