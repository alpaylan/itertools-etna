# itertools — Injected Bugs

Total mutations: 4

## Bug Index

| # | Name | Variant | File | Injection | Fix Commit |
|---|------|---------|------|-----------|------------|
| 1 | `MergeJoinBy::size_hint overflow` | `merge_join_size_hint_overflow_9f41c18_1` | `patches/merge_join_size_hint_overflow_9f41c18_1.patch` | `patch` | `9f41c18435249691cb06c0e98ca5653a3d02ed57` |
| 2 | `combinations(0) yields [vec![]]` | `combinations_zero_empty_13aa10e_1` | `patches/combinations_zero_empty_13aa10e_1.patch` | `patch` | `13aa10e27a6bb5b5dd70cb677924af5846862560` |
| 3 | `CombinationsWithReplacement::size_hint overflow` | `cwr_remaining_overflow_c13ee58_1` | `patches/cwr_remaining_overflow_c13ee58_1.patch` | `patch` | `c13ee581247fb009dbd12f7685b155e8c6bdcff5` |
| 4 | `kmerge heapify iteration order` | `kmerge_heapify_order_ca70258_1` | `patches/kmerge_heapify_order_ca70258_1.patch` | `patch` | `ca7025816a263ab7b57f439962341309a1073273` |

## Property Mapping

| Variant | Property | Witness(es) |
|---------|----------|-------------|
| `merge_join_size_hint_overflow_9f41c18_1` | `property_merge_join_size_hint_overflow` | `witness_merge_join_size_hint_overflow_case_max_plus_max` |
| `combinations_zero_empty_13aa10e_1` | `property_combinations_zero` | `witness_combinations_zero_case_small_pool` |
| `cwr_remaining_overflow_c13ee58_1` | `property_cwr_size_hint_overflow` | `witness_cwr_size_hint_overflow_case_huge_pool` |
| `kmerge_heapify_order_ca70258_1` | `property_kmerge_sorted` | `witness_kmerge_sorted_case_descending_starts` |

## Framework Coverage

| Property | proptest | quickcheck | crabcheck | hegel |
|----------|---------:|-----------:|----------:|------:|
| `property_merge_join_size_hint_overflow` | ✓ | ✓ | ✓ | ✓ |
| `property_combinations_zero` | ✓ | ✓ | ✓ | ✓ |
| `property_cwr_size_hint_overflow` | ✓ | ✓ | ✓ | ✓ |
| `property_kmerge_sorted` | ✓ | ✓ | ✓ | ✓ |

## Bug Details

### 1. MergeJoinBy::size_hint overflow

- **Variant**: `merge_join_size_hint_overflow_9f41c18_1`
- **Location**: `patches/merge_join_size_hint_overflow_9f41c18_1.patch`
- **Property**: `property_merge_join_size_hint_overflow`
- **Witness(es)**: `witness_merge_join_size_hint_overflow_case_max_plus_max`
- **Fix commit**: `9f41c18435249691cb06c0e98ca5653a3d02ed57` — `Fix potential overflow in MergeJoinBy::size_hint`
- **Invariant violated**: `MergeJoinBy`'s `size_hint` upper bound must never wrap on arithmetic overflow. `Iterator::size_hint` returns `Option<usize>`, where `None` represents "cannot be determined" (including when the real bound exceeds `usize::MAX`). The merged length is at most `a.len() + b.len()`, so when both upper bounds are `usize`, the sum must use `checked_add` and return `None` on overflow.
- **How the mutation triggers**: Reverts the `size_hint` upper-bound computation from `x.checked_add(y)` to `Some(x + y)`. The property passes two upper bounds that sum to `> usize::MAX` via an `OpaqueIter` that reports a huge upper hint while yielding nothing. On the buggy variant, the `x + y` either panics (debug) or silently wraps (release); either outcome fails the property — only graceful `None` is accepted.

### 2. combinations(0) yields [vec![]]

- **Variant**: `combinations_zero_empty_13aa10e_1`
- **Location**: `patches/combinations_zero_empty_13aa10e_1.patch`
- **Property**: `property_combinations_zero`
- **Witness(es)**: `witness_combinations_zero_case_small_pool`
- **Fix commit**: `13aa10e27a6bb5b5dd70cb677924af5846862560` — `Fix combinations(0) and combinations_with_replacement(0)`
- **Invariant violated**: `(a..b).combinations(0)` and `(a..b).combinations_with_replacement(0)` must each yield exactly one empty combination, `vec![vec![]]`. The empty combination is always a valid 0-length combination, independent of pool size (mirrors `choose(n, 0) = 1`).
- **How the mutation triggers**: Short-circuits both iterators when `k == 0`: adds `self.k() == 0 ||` to the `done` check inside `CombinationsGeneric::init`, and flips the empty-indices guard in `CombinationsWithReplacementGeneric::next` so empty indices immediately return `None`. The property asserts the collected output equals `vec![Vec::new()]`; under the mutation it collects to an empty `Vec<Vec<u32>>` and reports `got [], expected [[]]`.

### 3. CombinationsWithReplacement::size_hint overflow

- **Variant**: `cwr_remaining_overflow_c13ee58_1`
- **Location**: `patches/cwr_remaining_overflow_c13ee58_1.patch`
- **Property**: `property_cwr_size_hint_overflow`
- **Witness(es)**: `witness_cwr_size_hint_overflow_case_huge_pool`
- **Fix commit**: `c13ee581247fb009dbd12f7685b155e8c6bdcff5` — `remaining_for: handle n + k - 1 overflowing`
- **Invariant violated**: `combinations_with_replacement(k)` exposes a `size_hint` that equals `binomial(n + k - 1, k)`. When `n + k - 1` would overflow `usize`, the upper bound must be `Option::None` — never a garbage wrapped value and never a panic.
- **How the mutation triggers**: Reverts the `count` helper inside `remaining_for` from a two-branch form (`n == 0` ⇒ `k.saturating_sub(1)`, else `(n - 1).checked_add(k)?`) back to the one-liner `checked_binomial((n + k).saturating_sub(1), k)`. Feeding `n = usize::MAX` and `k >= 2` through this computes `n + k` which overflows — panicking in debug, wrapping in release. The property wraps the `size_hint()` call in `catch_unwind`: both a panic and a `Some(u)` result are failures, only a clean `None` passes.

### 4. kmerge heapify iteration order

- **Variant**: `kmerge_heapify_order_ca70258_1`
- **Location**: `patches/kmerge_heapify_order_ca70258_1.patch`
- **Property**: `property_kmerge_sorted`
- **Witness(es)**: `witness_kmerge_sorted_case_descending_starts`
- **Fix commit**: `ca7025816a263ab7b57f439962341309a1073273` — `Fix bug in kmerge (heapify)`
- **Invariant violated**: `Itertools::kmerge()` on sorted sub-iterators must produce a sorted merge equal to the sort of the concatenation. The standard min-heap construction via repeated `sift_down` requires iterating internal node indices **bottom-up** (`(0..n/2).rev()`); forward iteration produces an invalid heap.
- **How the mutation triggers**: Flips the loop bound in `heapify` from `(0..data.len() / 2).rev()` to `0..data.len() / 2`. With four sorted inputs whose heads are `3, 2, 1, 0` (i.e. sub-iterators starting in descending order of their first element), the buggy forward iteration places `1` at the root instead of `0`, so `KMerge::next` yields `1` before `0`. The property compares the collected merge against the sorted concatenation and fails with a `got … expected …` diff.
