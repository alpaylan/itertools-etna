# itertools — ETNA Tasks

Total tasks: 16

## Task Index

| Task | Variant | Framework | Property | Witness |
|------|---------|-----------|----------|---------|
| 001 | `combinations_zero_empty_13aa10e_1` | proptest | `CombinationsZero` | `witness_combinations_zero_case_small_pool` |
| 002 | `combinations_zero_empty_13aa10e_1` | quickcheck | `CombinationsZero` | `witness_combinations_zero_case_small_pool` |
| 003 | `combinations_zero_empty_13aa10e_1` | crabcheck | `CombinationsZero` | `witness_combinations_zero_case_small_pool` |
| 004 | `combinations_zero_empty_13aa10e_1` | hegel | `CombinationsZero` | `witness_combinations_zero_case_small_pool` |
| 005 | `cwr_remaining_overflow_c13ee58_1` | proptest | `CwrSizeHintOverflow` | `witness_cwr_size_hint_overflow_case_huge_pool` |
| 006 | `cwr_remaining_overflow_c13ee58_1` | quickcheck | `CwrSizeHintOverflow` | `witness_cwr_size_hint_overflow_case_huge_pool` |
| 007 | `cwr_remaining_overflow_c13ee58_1` | crabcheck | `CwrSizeHintOverflow` | `witness_cwr_size_hint_overflow_case_huge_pool` |
| 008 | `cwr_remaining_overflow_c13ee58_1` | hegel | `CwrSizeHintOverflow` | `witness_cwr_size_hint_overflow_case_huge_pool` |
| 009 | `kmerge_heapify_order_ca70258_1` | proptest | `KmergeSorted` | `witness_kmerge_sorted_case_descending_starts` |
| 010 | `kmerge_heapify_order_ca70258_1` | quickcheck | `KmergeSorted` | `witness_kmerge_sorted_case_descending_starts` |
| 011 | `kmerge_heapify_order_ca70258_1` | crabcheck | `KmergeSorted` | `witness_kmerge_sorted_case_descending_starts` |
| 012 | `kmerge_heapify_order_ca70258_1` | hegel | `KmergeSorted` | `witness_kmerge_sorted_case_descending_starts` |
| 013 | `merge_join_size_hint_overflow_9f41c18_1` | proptest | `MergeJoinSizeHintOverflow` | `witness_merge_join_size_hint_overflow_case_max_plus_max` |
| 014 | `merge_join_size_hint_overflow_9f41c18_1` | quickcheck | `MergeJoinSizeHintOverflow` | `witness_merge_join_size_hint_overflow_case_max_plus_max` |
| 015 | `merge_join_size_hint_overflow_9f41c18_1` | crabcheck | `MergeJoinSizeHintOverflow` | `witness_merge_join_size_hint_overflow_case_max_plus_max` |
| 016 | `merge_join_size_hint_overflow_9f41c18_1` | hegel | `MergeJoinSizeHintOverflow` | `witness_merge_join_size_hint_overflow_case_max_plus_max` |

## Witness Catalog

- `witness_combinations_zero_case_small_pool` — base passes, variant fails
- `witness_cwr_size_hint_overflow_case_huge_pool` — base passes, variant fails
- `witness_kmerge_sorted_case_descending_starts` — base passes, variant fails
- `witness_merge_join_size_hint_overflow_case_max_plus_max` — base passes, variant fails
