//! ETNA framework-neutral property functions for the itertools crate.
//!
//! Each `property_<name>` is a pure function taking concrete, owned inputs
//! and returning `PropertyResult`. Framework adapters in `src/bin/etna.rs`
//! and witness tests in `tests/etna_witnesses.rs` all call these functions
//! directly.

#![allow(missing_docs)]

use std::panic;

use crate::Itertools;

#[derive(Debug)]
pub enum PropertyResult {
    Pass,
    Fail(String),
    Discard,
}

/// Invariant: `MergeJoinBy`'s `size_hint` upper bound must never wrap on
/// overflow — the documented contract for `Iterator::size_hint` is `Option`
/// where `None` represents "cannot be determined" (including when the real
/// bound exceeds `usize::MAX`). The real output length is at most
/// `a.len() + b.len()`, so when both upper bounds are `usize`, their sum
/// must use `checked_add` — never `+` — so overflow returns `None`.
///
/// Bug this catches:
/// - `merge_join_size_hint_overflow_9f41c18_1`: pre-fix, the upper bound
///   was `Some(x + y)`, which in release mode silently wraps. Property
///   calls `.merge_join_by(...)` on two iterators whose upper bounds add
///   to `> usize::MAX`, reads the iterator's `size_hint()`, and checks
///   that the upper bound is `None` (the only correct answer under
///   overflow).
pub fn property_merge_join_size_hint_overflow(a_upper: usize, b_upper: usize) -> PropertyResult {
    // Force overflow when `a_upper + b_upper > usize::MAX`. We pick pairs
    // that force overflow to exercise the bug; otherwise, the property
    // still checks the normal correctness of the sum.
    let (a_upper, b_upper) = (a_upper | (1usize << (usize::BITS - 1)), b_upper | 1);

    // Use OpaqueIter which reports `size_hint = (0, Some(upper))` but
    // iterates as an empty iterator, to keep the test fast.
    let left = OpaqueIter { upper: a_upper };
    let right = OpaqueIter { upper: b_upper };

    let merged = left.merge_join_by(right, |_a: &u8, _b: &u8| std::cmp::Ordering::Equal);
    let sh = merged.size_hint();

    let (_, upper) = sh;
    let true_sum = a_upper.checked_add(b_upper);
    match (true_sum, upper) {
        (Some(s), Some(u)) if u == s => PropertyResult::Pass,
        (None, None) => PropertyResult::Pass,
        (Some(_), None) => PropertyResult::Pass, // looser hint is allowed
        (None, Some(u)) => PropertyResult::Fail(format!(
            "MergeJoinBy::size_hint wraps on overflow: got Some({}), expected None (a={}, b={})",
            u, a_upper, b_upper
        )),
        (Some(s), Some(u)) => PropertyResult::Fail(format!(
            "MergeJoinBy::size_hint mismatch: got Some({}), expected Some({}) (a={}, b={})",
            u, s, a_upper, b_upper
        )),
    }
}

/// An iterator that reports a fixed upper `size_hint` but yields nothing.
/// Used to poke `size_hint` logic without actually generating many items.
#[derive(Clone)]
struct OpaqueIter {
    upper: usize,
}

impl Iterator for OpaqueIter {
    type Item = u8;
    fn next(&mut self) -> Option<u8> {
        None
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, Some(self.upper))
    }
}

/// Invariant: `(a..b).combinations(0)` must yield exactly one empty
/// combination: `vec![vec![]]`. The empty combination is always a valid
/// 0-length combination, independent of pool size.
///
/// Bug this catches:
/// - `combinations_zero_empty_13aa10e_1`: pre-fix, `combinations(0)` on
///   a non-empty iterator short-circuited to `None` (yielded nothing).
///   Property constructs `combinations(0)` on a small range and checks
///   the produced list equals `[vec![]]`.
pub fn property_combinations_zero(pool_len: u8) -> PropertyResult {
    let n = (pool_len % 16) as usize; // 0..=15
    let out: Vec<Vec<u32>> = (0..n as u32).combinations(0).collect();
    let expected: Vec<Vec<u32>> = vec![Vec::new()];
    if out != expected {
        return PropertyResult::Fail(format!(
            "(0..{}).combinations(0): got {:?}, expected {:?}",
            n, out, expected
        ));
    }

    // Also check combinations_with_replacement(0) — same invariant.
    let out: Vec<Vec<u32>> = (0..n as u32).combinations_with_replacement(0).collect();
    if out != expected {
        return PropertyResult::Fail(format!(
            "(0..{}).combinations_with_replacement(0): got {:?}, expected {:?}",
            n, out, expected
        ));
    }
    PropertyResult::Pass
}

/// Wider variant of `property_combinations_zero` that exercises the
/// general `combinations(k)` and `combinations_with_replacement(k)`
/// invariants on a randomized pool of varied length and a randomized
/// `k`. The same bug (`combinations_zero_empty_13aa10e_1`) surfaces
/// probabilistically when `k == 0` and `pool` is non-empty — but the
/// generator now produces library-faithful inputs the rest of the time.
///
/// Invariants tested:
/// - For any pool of length `n` and any `k`, `combinations(k)`
///   yields exactly `binomial(n, k)` distinct sorted sub-sequences.
/// - For `k == 0`, the result is exactly `[vec![]]`, regardless of `n`.
/// - The same holds for `combinations_with_replacement(k)` with count
///   `binomial(n + k - 1, k)` for `n >= 1` (or `1` when `k == 0`).
pub fn property_combinations_general(pool: Vec<u32>, k_byte: u8) -> PropertyResult {
    let n = pool.len();
    // k in 0..=min(n, 8) — keep cost bounded but include 0 (the bug-trigger).
    // Bias the distribution so k=0 happens often (1/4 of the time) but
    // most of the time we exercise normal combinations.
    let k = match k_byte % 4 {
        0 => 0usize,                                      // bug-trigger path
        1 => 1usize.min(n),                               // small k
        2 => (k_byte as usize % (n + 1).max(1)).min(8),   // arbitrary k <= n
        _ => ((k_byte as usize >> 2) % (n + 1).max(1)).min(8),
    };

    // combinations(k): expected count = C(n, k)
    let got: Vec<Vec<u32>> = pool.iter().copied().combinations(k).collect();
    let expected_count = binom(n, k);
    if got.len() != expected_count {
        return PropertyResult::Fail(format!(
            "combinations({}): got {} sequences, expected {} (pool={:?})",
            k,
            got.len(),
            expected_count,
            pool
        ));
    }
    if k == 0 {
        let expected: Vec<Vec<u32>> = vec![Vec::new()];
        if got != expected {
            return PropertyResult::Fail(format!(
                "combinations(0) on pool {:?}: got {:?}, expected {:?}",
                pool, got, expected
            ));
        }
    }

    // combinations_with_replacement(k): expected count = C(n + k - 1, k)
    // (with the convention C(0, 0) = 1 when n == 0 and k == 0).
    let got_cwr: Vec<Vec<u32>> = pool.iter().copied().combinations_with_replacement(k).collect();
    let expected_cwr_count = if n == 0 && k > 0 {
        0
    } else if k == 0 {
        1
    } else {
        binom(n + k - 1, k)
    };
    if got_cwr.len() != expected_cwr_count {
        return PropertyResult::Fail(format!(
            "combinations_with_replacement({}): got {} sequences, expected {} (pool={:?})",
            k,
            got_cwr.len(),
            expected_cwr_count,
            pool
        ));
    }
    if k == 0 {
        let expected: Vec<Vec<u32>> = vec![Vec::new()];
        if got_cwr != expected {
            return PropertyResult::Fail(format!(
                "combinations_with_replacement(0) on pool {:?}: got {:?}, expected {:?}",
                pool, got_cwr, expected
            ));
        }
    }

    PropertyResult::Pass
}

/// Plain integer binomial coefficient. Returns 0 if `k > n`. Capped to
/// avoid overflow on the bounded inputs we generate (n <= 32, k <= 8).
fn binom(n: usize, k: usize) -> usize {
    if k > n {
        return 0;
    }
    let k = k.min(n - k);
    let mut num: u128 = 1;
    let mut den: u128 = 1;
    for i in 0..k {
        num = num.saturating_mul((n - i) as u128);
        den = den.saturating_mul((i + 1) as u128);
    }
    (num / den) as usize
}

/// Invariant: `combinations_with_replacement(k)` exposes a `size_hint`
/// that equals `binomial(n + k - 1, k)`; the internal `remaining_for`
/// helper must not overflow while computing `n + k - 1` for extreme
/// `n` and `k` values. When the count would overflow `usize`, the hint
/// must be `Option::None` — never a garbage wrapped value.
///
/// Bug this catches:
/// - `cwr_remaining_overflow_c13ee58_1`: pre-fix, the helper computed
///   `(n + k).saturating_sub(1)`, which overflowed `n + k` for large
///   inputs and then saturated to a wrapped value. The fixed code
///   routes `n == 0` through `k.saturating_sub(1)` and the general
///   case through `(n - 1).checked_add(k)?`.
///
/// Property uses an iterator that reports a huge but fake `size_hint`
/// (so that the size computation is exercised without actually
/// allocating). It then checks that for `n = usize::MAX` and
/// `k = 2`, the upper bound is `None` — overflow propagates correctly.
pub fn property_cwr_size_hint_overflow(k: u8) -> PropertyResult {
    // k in 2..=257. For k >= 2 and n = usize::MAX, binomial(n + k - 1, k)
    // always overflows usize, so the only correct upper bound is None.
    // The buggy pre-fix code computes `n + k - 1` via `(n + k).saturating_sub(1)`
    // which panics (debug) or wraps (release) on `n + k`.
    let k = (k as usize).saturating_add(2);
    let base = OpaqueIter { upper: usize::MAX };
    // Catch panics from the library-under-test: the buggy variant panics in
    // debug mode at `n + k`. Either a panic or a Some(...) result fails the
    // property; only `None` (graceful overflow) is acceptable.
    let cwr = base.combinations_with_replacement(k);
    let res = panic::catch_unwind(panic::AssertUnwindSafe(|| cwr.size_hint()));
    match res {
        Ok((_, Some(u))) => PropertyResult::Fail(format!(
            "cwr size_hint on huge n: expected None, got Some({}) (k={})",
            u, k
        )),
        Ok((_, None)) => PropertyResult::Pass,
        Err(_) => PropertyResult::Fail(format!(
            "cwr size_hint panicked on n=usize::MAX, k={}",
            k
        )),
    }
}

/// Wider variant of `property_cwr_size_hint_overflow` that exercises
/// the `combinations_with_replacement` `size_hint` invariant across a
/// random distribution of pool sizes (small, medium, and `usize::MAX`)
/// and `k` values. The bug surfaces probabilistically when the pool's
/// reported upper hint is `usize::MAX` and `k >= 2`; otherwise the
/// property exercises the normal correctness path.
///
/// Invariants tested:
/// - For finite `n` and `k`: `cwr.size_hint().1 == Some(binomial(n + k - 1, k))`
///   (with the conventions: `n == 0 && k == 0` → `Some(1)`,
///   `n == 0 && k > 0` → `Some(0)`).
/// - For `n + k - 1` overflowing `usize`: `cwr.size_hint().1 == None`.
/// - The library must never panic computing the size hint.
pub fn property_cwr_size_hint_general(n_choice: u8, k_byte: u8) -> PropertyResult {
    // n_choice picks the pool's reported upper bound: small library-faithful
    // values most of the time, with two extreme/overflow buckets that hit
    // the bug.
    let n: usize = match n_choice % 8 {
        0 => 0,
        1 => 1,
        2 => 2,
        3 => 4,
        4 => 16,
        5 => 64,
        6 => usize::MAX, // bug-trigger bucket
        _ => usize::MAX / 2,
    };
    // k in 0..=8 mostly; sometimes very large. Bug needs k >= 2 + n near MAX.
    let k: usize = match k_byte % 16 {
        0 => 0,
        1 => 1,
        2 => 2, // bug-trigger
        3 => 3,
        4 => 5,
        5 => 8,
        6 => 16,
        7 => 32,
        v => (v as usize).saturating_add(2),
    };

    let base = OpaqueIter { upper: n };
    let cwr = base.combinations_with_replacement(k);
    let res = panic::catch_unwind(panic::AssertUnwindSafe(|| cwr.size_hint()));
    let (_, upper) = match res {
        Ok(sh) => sh,
        Err(_) => {
            return PropertyResult::Fail(format!(
                "cwr size_hint panicked on n={}, k={}",
                n, k
            ));
        }
    };

    // Compute the expected upper hint.
    // For n == 0:
    //   k == 0 → Some(1)
    //   k >= 1 → Some(0) (no positions to fill)
    // For n >= 1:
    //   k == 0 → Some(1)
    //   else compute C(n + k - 1, k) using checked arithmetic; on
    //   overflow the only acceptable upper bound is None.
    let expected: Option<usize> = if n == 0 {
        if k == 0 {
            Some(1)
        } else {
            Some(0)
        }
    } else if k == 0 {
        Some(1)
    } else {
        match (n - 1).checked_add(k) {
            None => None,
            Some(positions) => checked_binom(positions, k),
        }
    };

    match (expected, upper) {
        (None, None) => PropertyResult::Pass,
        (None, Some(u)) => PropertyResult::Fail(format!(
            "cwr size_hint on (n={}, k={}): expected None (overflow), got Some({})",
            n, k, u
        )),
        (Some(e), Some(u)) if e == u => PropertyResult::Pass,
        (Some(_), None) => PropertyResult::Pass, // looser hint allowed
        (Some(e), Some(u)) => PropertyResult::Fail(format!(
            "cwr size_hint on (n={}, k={}): got Some({}), expected Some({})",
            n, k, u, e
        )),
    }
}

/// Checked binomial coefficient. Returns `None` on overflow, `Some(0)`
/// when k > n.
fn checked_binom(n: usize, k: usize) -> Option<usize> {
    if k > n {
        return Some(0);
    }
    let k = k.min(n - k);
    let mut result: usize = 1;
    for i in 0..k {
        let num = n.checked_sub(i)?;
        result = result.checked_mul(num)?;
        result /= i + 1;
    }
    Some(result)
}

/// Invariant: `Itertools::kmerge()` on a `Vec<Vec<T>>` of sorted sequences
/// produces a single sorted sequence equal to the sort of the concatenation.
///
/// Bug this catches:
/// - `kmerge_heapify_order_ca70258_1`: pre-fix, `heapify` iterated indices
///   in `0..data.len() / 2` (forward) instead of `.rev()`. For more than
///   a handful of inputs this builds an invalid heap and yields an
///   out-of-order merge. Property builds several sorted `Vec<i32>`
///   inputs, kmerges, and asserts the output equals their sorted
///   concatenation.
pub fn property_kmerge_sorted(inputs: Vec<Vec<i32>>) -> PropertyResult {
    // Sort each sub-vec so kmerge has sorted inputs.
    let mut sorted_inputs: Vec<Vec<i32>> = inputs.into_iter().collect();
    for v in &mut sorted_inputs {
        v.sort();
    }
    // Expected: sort of the concatenation.
    let mut concat: Vec<i32> = sorted_inputs.iter().flatten().copied().collect();
    concat.sort();

    // Catch panics in kmerge — if it panics, the property fails.
    let inputs_clone = sorted_inputs.clone();
    let got_result = panic::catch_unwind(panic::AssertUnwindSafe(|| {
        let got: Vec<i32> = inputs_clone.into_iter().kmerge().collect();
        got
    }));
    match got_result {
        Ok(got) => {
            if got != concat {
                PropertyResult::Fail(format!(
                    "kmerge: got {:?}, expected {:?} (inputs {:?})",
                    got, concat, sorted_inputs
                ))
            } else {
                PropertyResult::Pass
            }
        }
        Err(_) => PropertyResult::Fail(format!(
            "kmerge panicked on inputs {:?}",
            sorted_inputs
        )),
    }
}
