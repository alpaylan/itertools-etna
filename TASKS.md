# itertools — ETNA Tasks

Total tasks: 16

ETNA tasks are **mutation/property/witness triplets**. Each row below is one runnable task.

## Task Index

| Task | Variant | Framework | Property | Witness | Command |
|------|---------|-----------|----------|---------|---------|
| 001  | `merge_join_size_hint_overflow_9f41c18_1` | proptest    | `property_merge_join_size_hint_overflow` | `witness_merge_join_size_hint_overflow_case_max_plus_max` | `cargo run --release --features etna --bin etna -- proptest MergeJoinSizeHintOverflow` |
| 002  | `merge_join_size_hint_overflow_9f41c18_1` | quickcheck  | `property_merge_join_size_hint_overflow` | `witness_merge_join_size_hint_overflow_case_max_plus_max` | `cargo run --release --features etna --bin etna -- quickcheck MergeJoinSizeHintOverflow` |
| 003  | `merge_join_size_hint_overflow_9f41c18_1` | crabcheck   | `property_merge_join_size_hint_overflow` | `witness_merge_join_size_hint_overflow_case_max_plus_max` | `cargo run --release --features etna --bin etna -- crabcheck MergeJoinSizeHintOverflow` |
| 004  | `merge_join_size_hint_overflow_9f41c18_1` | hegel       | `property_merge_join_size_hint_overflow` | `witness_merge_join_size_hint_overflow_case_max_plus_max` | `cargo run --release --features etna --bin etna -- hegel MergeJoinSizeHintOverflow` |
| 005  | `combinations_zero_empty_13aa10e_1`       | proptest    | `property_combinations_zero`             | `witness_combinations_zero_case_small_pool`               | `cargo run --release --features etna --bin etna -- proptest CombinationsZero` |
| 006  | `combinations_zero_empty_13aa10e_1`       | quickcheck  | `property_combinations_zero`             | `witness_combinations_zero_case_small_pool`               | `cargo run --release --features etna --bin etna -- quickcheck CombinationsZero` |
| 007  | `combinations_zero_empty_13aa10e_1`       | crabcheck   | `property_combinations_zero`             | `witness_combinations_zero_case_small_pool`               | `cargo run --release --features etna --bin etna -- crabcheck CombinationsZero` |
| 008  | `combinations_zero_empty_13aa10e_1`       | hegel       | `property_combinations_zero`             | `witness_combinations_zero_case_small_pool`               | `cargo run --release --features etna --bin etna -- hegel CombinationsZero` |
| 009  | `cwr_remaining_overflow_c13ee58_1`        | proptest    | `property_cwr_size_hint_overflow`        | `witness_cwr_size_hint_overflow_case_huge_pool`           | `cargo run --release --features etna --bin etna -- proptest CwrSizeHintOverflow` |
| 010  | `cwr_remaining_overflow_c13ee58_1`        | quickcheck  | `property_cwr_size_hint_overflow`        | `witness_cwr_size_hint_overflow_case_huge_pool`           | `cargo run --release --features etna --bin etna -- quickcheck CwrSizeHintOverflow` |
| 011  | `cwr_remaining_overflow_c13ee58_1`        | crabcheck   | `property_cwr_size_hint_overflow`        | `witness_cwr_size_hint_overflow_case_huge_pool`           | `cargo run --release --features etna --bin etna -- crabcheck CwrSizeHintOverflow` |
| 012  | `cwr_remaining_overflow_c13ee58_1`        | hegel       | `property_cwr_size_hint_overflow`        | `witness_cwr_size_hint_overflow_case_huge_pool`           | `cargo run --release --features etna --bin etna -- hegel CwrSizeHintOverflow` |
| 013  | `kmerge_heapify_order_ca70258_1`          | proptest    | `property_kmerge_sorted`                 | `witness_kmerge_sorted_case_descending_starts`            | `cargo run --release --features etna --bin etna -- proptest KmergeSorted` |
| 014  | `kmerge_heapify_order_ca70258_1`          | quickcheck  | `property_kmerge_sorted`                 | `witness_kmerge_sorted_case_descending_starts`            | `cargo run --release --features etna --bin etna -- quickcheck KmergeSorted` |
| 015  | `kmerge_heapify_order_ca70258_1`          | crabcheck   | `property_kmerge_sorted`                 | `witness_kmerge_sorted_case_descending_starts`            | `cargo run --release --features etna --bin etna -- crabcheck KmergeSorted` |
| 016  | `kmerge_heapify_order_ca70258_1`          | hegel       | `property_kmerge_sorted`                 | `witness_kmerge_sorted_case_descending_starts`            | `cargo run --release --features etna --bin etna -- hegel KmergeSorted` |

## Witness catalog

Each witness is a deterministic concrete test. Base build: passes. Variant-active build: fails.

- `witness_merge_join_size_hint_overflow_case_max_plus_max` — calls `property_merge_join_size_hint_overflow(usize::MAX, usize::MAX)`. The property forces the high bit on both inputs, builds two `OpaqueIter` values reporting those upper hints, calls `left.merge_join_by(right, …).size_hint()`, and accepts only the truly-correct `None` upper bound. Base: `checked_add` returns `None`. Variant: `Some(x + y)` either panics (debug) or wraps, both of which fail the property.
- `witness_combinations_zero_case_small_pool` — calls `property_combinations_zero(5)`. The property collects both `(0..5).combinations(0)` and `(0..5).combinations_with_replacement(0)` and asserts each equals `vec![Vec::new()]`. Base: both iterators yield a single empty vector. Variant: both short-circuit to empty output, so the property fails with `got [], expected [[]]`.
- `witness_cwr_size_hint_overflow_case_huge_pool` — calls `property_cwr_size_hint_overflow(1)` (so `k = 3`). The property builds an `OpaqueIter { upper: usize::MAX }`, wraps `cwr.size_hint()` in `panic::catch_unwind`, and accepts only `(_, None)`. Base: the two-branch `count` helper returns `None` on overflow cleanly. Variant: `(n + k).saturating_sub(1)` either panics (debug) or wraps (release); in debug the property fails with `cwr size_hint panicked on n=usize::MAX, k=3`.
- `witness_kmerge_sorted_case_descending_starts` — calls `property_kmerge_sorted(vec![[3,4,5,6,7,8,9], [2,4,6,8], [1,5,9], [0,10]])`. Head values `3, 2, 1, 0` are in descending order, which is the worst case for the heapify direction bug. Base: bottom-up heapify builds a proper min-heap, kmerge yields the sorted concatenation. Variant: forward heapify leaves the heap invalid, so the first element is `1` instead of `0` and the property fails with a `got/expected` diff.
