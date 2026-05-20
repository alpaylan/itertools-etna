// Crabcheck fault-localization runner for itertools.
// Self-contained. src/bin/etna.rs untouched.

use std::fmt;

use crabcheck::profiling::quickcheck;
use crabcheck::quickcheck::{Arbitrary, Mutate};
use itertools::etna::{
    property_combinations_general, property_cwr_size_hint_general,
    property_kmerge_sorted, property_merge_join_size_hint_overflow, PropertyResult,
};
use rand_etna::Rng;

// ---------- wrapper newtypes (mirroring src/bin/etna.rs) ----------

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

// ---------- Arbitrary (ported from crabcheck section of src/bin/etna.rs) ----------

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
        CombinationsZeroInput { pool, k_byte: rng.random::<u8>() }
    }
}

impl<R: Rng> Arbitrary<R> for CwrOverflowInput {
    fn generate(rng: &mut R, _n: usize) -> Self {
        CwrOverflowInput { n_choice: rng.random::<u8>(), k_byte: rng.random::<u8>() }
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
        KmergeInput { inputs: (0..n).map(|_| cc_gen_small_vec_i32(rng)).collect() }
    }
}

// ---------- Mutate (single-point perturbations) ----------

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
        // Mutation strategy: 50% chance to flip a bit in k_byte, otherwise
        // resize the pool (grow or shrink by one).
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
            return KmergeInput { inputs: vec![cc_gen_small_vec_i32(rng)] };
        }
        let mut out = self.clone();
        let which = rng.random_range(0..out.inputs.len());
        let sub = &mut out.inputs[which];
        if sub.is_empty() {
            sub.push((rng.random::<i32>()) % 200);
        } else {
            // Nudge one element by ±[1..=5]; keep the sub-iterator sorted so
            // the bug-triggering "heads are in descending order across
            // sub-iters" invariant isn't trivially destroyed by the mutation.
            let i = rng.random_range(0..sub.len());
            let delta: i32 = (rng.random_range(1..=5i32)) * if rng.random_bool(0.5) { 1 } else { -1 };
            sub[i] = sub[i].saturating_add(delta);
            sub.sort();
        }
        out
    }
}

// ---------- dispatch ----------

fn to_opt(r: PropertyResult) -> Option<bool> {
    match r {
        PropertyResult::Pass => Some(true),
        PropertyResult::Fail(_) => Some(false),
        PropertyResult::Discard => None,
    }
}


fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    if args.len() < 3 {
        eprintln!("Usage: {} <tool> <property> [tests]", args[0]);
        eprintln!("  tool:     crabcheck");
        eprintln!("  property: MergeJoinSizeHintOverflow | CombinationsZero | CwrSizeHintOverflow | KmergeSorted");
        return;
    }
    let tool = args[1].as_str();
    let property = args[2].as_str();

    let result = match (tool, property) {
        ("crabcheck", "MergeJoinSizeHintOverflow") => {
            quickcheck(|i: MergeJoinInput| {
                to_opt(property_merge_join_size_hint_overflow(i.a_upper, i.b_upper))
            })
        },
        ("crabcheck", "CombinationsZero") => {
            quickcheck(|i: CombinationsZeroInput| {
                to_opt(property_combinations_general(i.pool, i.k_byte))
            })
        },
        ("crabcheck", "CwrSizeHintOverflow") => {
            quickcheck(|i: CwrOverflowInput| {
                to_opt(property_cwr_size_hint_general(i.n_choice, i.k_byte))
            })
        },
        ("crabcheck", "KmergeSorted") => {
            quickcheck(|i: KmergeInput| to_opt(property_kmerge_sorted(i.inputs)))
        },
        _ => panic!("Unknown tool or property: {tool} {property}"),
    };

    println!("Result: {:?}", result);
}
