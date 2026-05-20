//! ETNA witness tests — each `witness_<name>_case_<tag>` calls one property
//! function with the exact canonical input embedded in the `etna` replay
//! path (src/bin/etna.rs). On base, every witness passes. On its paired
//! variant branch (patched with the bug), the corresponding witness fails.
//!
//! Keep the inputs here in sync with `canonical_*` in src/bin/etna.rs.

#![cfg(feature = "etna")]

use itertools::etna::{
    property_combinations_general, property_cwr_size_hint_general,
    property_kmerge_sorted, property_merge_join_size_hint_overflow, PropertyResult,
};

fn assert_pass(r: PropertyResult) {
    match r {
        PropertyResult::Pass | PropertyResult::Discard => {}
        PropertyResult::Fail(m) => panic!("property failed: {}", m),
    }
}

/// Triggers `merge_join_size_hint_overflow_9f41c18_1`. Two iterators whose
/// upper size hints together exceed `usize::MAX` — the unchecked `Some(x + y)`
/// will wrap, so the fixed `checked_add` is the only way to produce `None`.
#[test]
fn witness_merge_join_size_hint_overflow_case_max_plus_max() {
    assert_pass(property_merge_join_size_hint_overflow(usize::MAX, usize::MAX));
}

/// Triggers `combinations_zero_empty_13aa10e_1`. `(0..5).combinations(0)`
/// under the buggy code short-circuits to empty; the fix yields
/// `vec![vec![]]`. Calls the wider `property_combinations_general` with
/// a non-empty pool and `k_byte = 0`, which selects `k = 0` — the
/// bug-trigger path.
#[test]
fn witness_combinations_zero_case_small_pool() {
    let pool: Vec<u32> = (0..5u32).collect();
    assert_pass(property_combinations_general(pool, 0));
}

/// Triggers `cwr_remaining_overflow_c13ee58_1`. A pool with
/// `size_hint = Some(usize::MAX)` paired with `k = 2` forces the
/// internal `n + k - 1` computation to overflow `n + k`. Calls the
/// wider `property_cwr_size_hint_general` with `n_choice = 6` (which
/// selects `n = usize::MAX`) and `k_byte = 2` (which selects `k = 2`).
#[test]
fn witness_cwr_size_hint_overflow_case_huge_pool() {
    assert_pass(property_cwr_size_hint_general(6, 2));
}

/// Triggers `kmerge_heapify_order_ca70258_1`. Four sorted inputs in
/// descending-start order expose the wrong heapify iteration direction.
#[test]
fn witness_kmerge_sorted_case_descending_starts() {
    assert_pass(property_kmerge_sorted(vec![
        vec![3, 4, 5, 6, 7, 8, 9],
        vec![2, 4, 6, 8],
        vec![1, 5, 9],
        vec![0, 10],
    ]));
}
