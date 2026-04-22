# itertools — Injected Bugs

ETNA workload for the Rust `itertools` crate. Each variant re-introduces one
historical bug-fix into a fresh patched branch and pairs it with a
framework-neutral property, four PBT adapters, and a deterministic witness
test.

Total mutations: 4

## Bug Index

| # | Variant | Name | Location | Injection | Fix Commit |
|---|---------|------|----------|-----------|------------|
| 1 | `combinations_zero_empty_13aa10e_1` | `combinations_zero_empty` | `src/combinations.rs` | `patch` | `13aa10e27a6bb5b5dd70cb677924af5846862560` |
| 2 | `cwr_remaining_overflow_c13ee58_1` | `cwr_remaining_overflow` | `src/combinations_with_replacement.rs` | `patch` | `c13ee581247fb009dbd12f7685b155e8c6bdcff5` |
| 3 | `kmerge_heapify_order_ca70258_1` | `kmerge_heapify_order` | `src/kmerge_impl.rs` | `patch` | `ca7025816a263ab7b57f439962341309a1073273` |
| 4 | `merge_join_size_hint_overflow_9f41c18_1` | `merge_join_size_hint_overflow` | `src/merge_join.rs` | `patch` | `9f41c18435249691cb06c0e98ca5653a3d02ed57` |

## Property Mapping

| Variant | Property | Witness(es) |
|---------|----------|-------------|
| `combinations_zero_empty_13aa10e_1` | `CombinationsZero` | `witness_combinations_zero_case_small_pool` |
| `cwr_remaining_overflow_c13ee58_1` | `CwrSizeHintOverflow` | `witness_cwr_size_hint_overflow_case_huge_pool` |
| `kmerge_heapify_order_ca70258_1` | `KmergeSorted` | `witness_kmerge_sorted_case_descending_starts` |
| `merge_join_size_hint_overflow_9f41c18_1` | `MergeJoinSizeHintOverflow` | `witness_merge_join_size_hint_overflow_case_max_plus_max` |

## Framework Coverage

| Property | proptest | quickcheck | crabcheck | hegel |
|----------|---------:|-----------:|----------:|------:|
| `CombinationsZero` | ✓ | ✓ | ✓ | ✓ |
| `CwrSizeHintOverflow` | ✓ | ✓ | ✓ | ✓ |
| `KmergeSorted` | ✓ | ✓ | ✓ | ✓ |
| `MergeJoinSizeHintOverflow` | ✓ | ✓ | ✓ | ✓ |

## Bug Details

### 1. combinations_zero_empty

- **Variant**: `combinations_zero_empty_13aa10e_1`
- **Location**: `src/combinations.rs`
- **Property**: `CombinationsZero`
- **Witness(es)**:
  - `witness_combinations_zero_case_small_pool`
- **Source**: Fix combinations(0) and combinations_with_replacement(0)
  > `combinations(0)` and `combinations_with_replacement(0)` short-circuited to an empty iterator, but mathematically they must yield exactly one empty combination (`vec![vec![]]`, matching `choose(n, 0) = 1`); the fix stops treating `k == 0` as "done".
- **Fix commit**: `13aa10e27a6bb5b5dd70cb677924af5846862560` — Fix combinations(0) and combinations_with_replacement(0)
- **Invariant violated**: `(a..b).combinations(0)` and `(a..b).combinations_with_replacement(0)` must each yield exactly one empty combination, `vec![vec![]]`. The empty combination is always a valid 0-length combination, independent of pool size (mirrors `choose(n, 0) = 1`).
- **How the mutation triggers**: Short-circuits both iterators when `k == 0`: adds `self.k() == 0 ||` to the `done` check inside `CombinationsGeneric::init`, and flips the empty-indices guard in `CombinationsWithReplacementGeneric::next` so empty indices immediately return `None`. The property asserts the collected output equals `vec![Vec::new()]`; under the mutation it collects to an empty `Vec<Vec<u32>>` and reports `got [], expected [[]]`.

### 2. cwr_remaining_overflow

- **Variant**: `cwr_remaining_overflow_c13ee58_1`
- **Location**: `src/combinations_with_replacement.rs`
- **Property**: `CwrSizeHintOverflow`
- **Witness(es)**:
  - `witness_cwr_size_hint_overflow_case_huge_pool`
- **Source**: remaining_for: handle n + k - 1 overflowing
  > `remaining_for` in `combinations_with_replacement` computed `checked_binomial((n + k).saturating_sub(1), k)`, which evaluates `n + k` eagerly; when `n` is near `usize::MAX` this overflows (panic in debug, wrap in release) instead of returning `None` from the size hint.
- **Fix commit**: `c13ee581247fb009dbd12f7685b155e8c6bdcff5` — remaining_for: handle n + k - 1 overflowing
- **Invariant violated**: `combinations_with_replacement(k)` exposes a `size_hint` that equals `binomial(n + k - 1, k)`. When `n + k - 1` would overflow `usize`, the upper bound must be `Option::None` — never a garbage wrapped value and never a panic.
- **How the mutation triggers**: Reverts the `count` helper inside `remaining_for` from a two-branch form (`n == 0` ⇒ `k.saturating_sub(1)`, else `(n - 1).checked_add(k)?`) back to the one-liner `checked_binomial((n + k).saturating_sub(1), k)`. Feeding `n = usize::MAX` and `k >= 2` through this computes `n + k` which overflows — panicking in debug, wrapping in release. The property wraps the `size_hint()` call in `catch_unwind`: both a panic and a `Some(u)` result are failures, only a clean `None` passes.

### 3. kmerge_heapify_order

- **Variant**: `kmerge_heapify_order_ca70258_1`
- **Location**: `src/kmerge_impl.rs`
- **Property**: `KmergeSorted`
- **Witness(es)**:
  - `witness_kmerge_sorted_case_descending_starts`
- **Source**: Fix bug in kmerge (heapify)
  > `kmerge`'s `heapify` iterated internal node indices forward (`0..n/2`) instead of bottom-up (`(0..n/2).rev()`); the forward order produced an invalid min-heap and the iterator yielded elements out of sorted order.
- **Fix commit**: `ca7025816a263ab7b57f439962341309a1073273` — Fix bug in kmerge (heapify)
- **Invariant violated**: `Itertools::kmerge()` on sorted sub-iterators must produce a sorted merge equal to the sort of the concatenation. The standard min-heap construction via repeated `sift_down` requires iterating internal node indices **bottom-up** (`(0..n/2).rev()`); forward iteration produces an invalid heap.
- **How the mutation triggers**: Flips the loop bound in `heapify` from `(0..data.len() / 2).rev()` to `0..data.len() / 2`. With four sorted inputs whose heads are `3, 2, 1, 0` (i.e. sub-iterators starting in descending order of their first element), the buggy forward iteration places `1` at the root instead of `0`, so `KMerge::next` yields `1` before `0`. The property compares the collected merge against the sorted concatenation and fails with a `got … expected …` diff.

### 4. merge_join_size_hint_overflow

- **Variant**: `merge_join_size_hint_overflow_9f41c18_1`
- **Location**: `src/merge_join.rs`
- **Property**: `MergeJoinSizeHintOverflow`
- **Witness(es)**:
  - `witness_merge_join_size_hint_overflow_case_max_plus_max`
- **Source**: Fix potential overflow in MergeJoinBy::size_hint
  > `MergeJoinBy::size_hint` added the two upstream upper bounds as plain `usize + usize`, so when both bounds were near `usize::MAX` the addition panicked in debug and silently wrapped in release; the fix uses `checked_add` and reports `None` on overflow.
- **Fix commit**: `9f41c18435249691cb06c0e98ca5653a3d02ed57` — Fix potential overflow in MergeJoinBy::size_hint
- **Invariant violated**: `MergeJoinBy`'s `size_hint` upper bound must never wrap on arithmetic overflow. `Iterator::size_hint` returns `Option<usize>`, where `None` represents "cannot be determined" (including when the real bound exceeds `usize::MAX`). The merged length is at most `a.len() + b.len()`, so when both upper bounds are `usize`, the sum must use `checked_add` and return `None` on overflow.
- **How the mutation triggers**: Reverts the `size_hint` upper-bound computation from `x.checked_add(y)` to `Some(x + y)`. The property passes two upper bounds that sum to `> usize::MAX` via an `OpaqueIter` that reports a huge upper hint while yielding nothing. On the buggy variant, the `x + y` either panics (debug) or silently wraps (release); either outcome fails the property — only graceful `None` is accepted.
