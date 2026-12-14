//! Exact `i64` lookup (`CustomColormap::color_at_i64`) against independent oracles.
//!
//! * Discrete maps are checked against a `BTreeMap<i64, [u8; 4]>`.
//! * Interval maps are checked against an `i128` oracle: every probed bound is an integer or
//!   a half-integer of small magnitude, an exact power of two, or infinite, so the oracle can
//!   state the expected membership without any floating-point comparison.
//!
//! ```sh
//! cargo test --no-default-features --test color_at_i64_oracle
//! ```

use cmaps::{ColormapSpace, CustomColormap};
use std::collections::BTreeMap;

const P53: i64 = 1 << 53;
const NONE: [u8; 4] = [0; 4];

/// A distinct, never-transparent colour per entry index.
fn color(i: usize) -> [u8; 4] {
    let i = u32::try_from(i).unwrap() + 1;
    let [a, b, c, _] = i.to_le_bytes();
    [a, b, c, 255]
}

/// Keys worth probing around any map: the map's own keys, their neighbours, and the
/// `u8` / `2^53` / `i64` edges.
fn probes(keys: impl IntoIterator<Item = i64>) -> Vec<i64> {
    let edges = [i64::MIN, -P53, -256, -1, 0, 1, 127, 255, 256, P53, i64::MAX];
    let mut out: Vec<i64> = keys
        .into_iter()
        .chain(edges)
        .flat_map(|k| (-2i64..=2).filter_map(move |d| k.checked_add(d)))
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Build a discrete map from `keys` (distinct colours, last duplicate wins) and check
/// `color_at_i64` against the `BTreeMap` oracle, and `color_at` wherever the cast is exact.
fn check_discrete(name: &str, keys: &[i64]) {
    let entries: Vec<(i64, [u8; 4])> = keys
        .iter()
        .enumerate()
        .map(|(i, &k)| (k, color(i)))
        .collect();
    let oracle: BTreeMap<i64, [u8; 4]> = entries.iter().copied().collect();
    let cmap = CustomColormap::discrete(entries).unwrap();

    for k in probes(keys.iter().copied()) {
        let want = oracle.get(&k).copied().unwrap_or(NONE);
        assert_eq!(cmap.color_at_i64(k), want, "{name}: color_at_i64({k})");
        if k.unsigned_abs() <= P53.unsigned_abs() {
            assert_eq!(cmap.color_at(k as f64), want, "{name}: color_at({k}.0)");
        }
    }
    // Zero collisions: every key yields its own colour.
    let distinct: std::collections::BTreeSet<[u8; 4]> =
        oracle.keys().map(|&k| cmap.color_at_i64(k)).collect();
    assert_eq!(distinct.len(), oracle.len(), "{name}: colliding keys");
}

#[test]
fn dense_discrete_maps_match_the_btreemap_oracle() {
    check_discrete("bytes", &(0..=255).collect::<Vec<_>>());
    check_discrete("small contiguous", &[3, 4, 5, 6, 7]);
    check_discrete("singleton", &[42]);
    check_discrete("singleton zero", &[0]);
    check_discrete("negative to positive", &(-300..=300).collect::<Vec<_>>());
    check_discrete("duplicates", &[7, 7, -7, 7, 300, -7, 300]);
    // Contiguous runs at the very ends of the range (span arithmetic must not overflow).
    check_discrete(
        "near i64::MIN",
        &(0..64).map(|d| i64::MIN + d).collect::<Vec<_>>(),
    );
    check_discrete(
        "near i64::MAX",
        &(0..64).map(|d| i64::MAX - d).collect::<Vec<_>>(),
    );
    check_discrete("full span", &[i64::MIN, 0, i64::MAX]);
}

#[test]
fn sparse_discrete_keys_beyond_2_pow_53_never_collide() {
    let keys = [
        P53 - 1,
        P53,
        P53 + 1,
        P53 + 2,
        -P53 + 1,
        -P53,
        -P53 - 1,
        -P53 - 2,
        i64::MIN,
        i64::MIN + 1,
        i64::MAX - 1,
        i64::MAX,
        // A few ordinary keys alongside, dense and sparse.
        0,
        255,
        256,
        -1,
    ];
    check_discrete("beyond 2^53", &keys);

    // The f64 entrypoint cannot tell these apart; the i64 one must.
    let cmap = CustomColormap::discrete([
        (P53, [1; 4]),
        (P53 + 1, [2; 4]),
        (-P53, [3; 4]),
        (-P53 - 1, [4; 4]),
        (i64::MAX - 1, [5; 4]),
        (i64::MAX, [6; 4]),
        (i64::MIN, [7; 4]),
        (i64::MIN + 1, [8; 4]),
    ])
    .unwrap();
    assert_eq!(cmap.color_at_i64(P53), [1; 4]);
    assert_eq!(cmap.color_at_i64(P53 + 1), [2; 4]);
    assert_eq!(cmap.color_at_i64(-P53), [3; 4]);
    assert_eq!(cmap.color_at_i64(-P53 - 1), [4; 4]);
    assert_eq!(cmap.color_at_i64(i64::MAX - 1), [5; 4]);
    assert_eq!(cmap.color_at_i64(i64::MAX), [6; 4]);
    assert_eq!(cmap.color_at_i64(i64::MIN), [7; 4]);
    assert_eq!(cmap.color_at_i64(i64::MIN + 1), [8; 4]);
    assert_eq!(cmap.color_at_i64(P53 + 2), NONE);
    assert_eq!(cmap.color_at_i64(i64::MAX - 2), NONE);

    // The documented limit of the f64 entrypoint: the cast collapses neighbours.
    assert_eq!(cmap.color_at((P53 + 1) as f64), [1; 4]);
    assert_eq!(cmap.color_at((-P53 - 1) as f64), [3; 4]);
    assert_eq!(cmap.color_at(i64::MAX as f64), NONE, "2^63 is not an i64");
    assert_eq!(cmap.color_at((i64::MIN + 1) as f64), [7; 4]);
}

#[test]
fn f64_discrete_lookup_handles_special_values() {
    let cmap = CustomColormap::discrete([
        (0, [1; 4]),
        (-3, [2; 4]),
        (i64::MIN, [3; 4]),
        (i64::MAX, [4; 4]),
    ])
    .unwrap();
    assert_eq!(cmap.color_at(0.0), [1; 4]);
    assert_eq!(cmap.color_at(-0.0), [1; 4]);
    assert_eq!(cmap.color_at(-3.0), [2; 4]);
    assert_eq!(cmap.color_at(-(2f64.powi(63))), [3; 4]);
    for odd in [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        0.5,
        -3.5,
        f64::MIN_POSITIVE,
        2f64.powi(63),
        i64::MAX as f64,
        -(2f64.powi(63)) * 1.5,
        f64::MAX,
        f64::MIN,
    ] {
        assert_eq!(cmap.color_at(odd), NONE, "{odd:e}");
    }
}

/// An interval bound the oracle can reason about exactly.
#[derive(Clone, Copy, Debug)]
enum Bound {
    NegInf,
    PosInf,
    /// `n / 2`, with `n` small enough (or `n / 2` a power of two) to be an exact `f64`.
    Halves(i128),
}

impl Bound {
    fn to_f64(self) -> f64 {
        match self {
            Self::NegInf => f64::NEG_INFINITY,
            Self::PosInf => f64::INFINITY,
            Self::Halves(n) => {
                let x = n as f64 / 2.0;
                // The oracle is only valid if the bound survived the conversion exactly.
                assert!(
                    x.fract() != 0.0 || x as i128 * 2 == n,
                    "inexact bound {n}/2"
                );
                x
            }
        }
    }

    /// `key >= self`, exactly.
    fn le_key(self, key: i64) -> bool {
        match self {
            Self::NegInf => true,
            Self::PosInf => false,
            Self::Halves(n) => n <= i128::from(key) * 2,
        }
    }
}

fn int(n: i128) -> Bound {
    Bound::Halves(n * 2)
}

#[test]
fn intervals_compare_integer_keys_exactly() {
    let two63 = 1i128 << 63;
    let p53 = i128::from(P53);
    let spans = [
        (Bound::NegInf, int(-two63), "below i64"),
        (int(-two63), int(-p53), "low"),
        (int(-p53), Bound::Halves(-5), "negative"), // [-2^53, -2.5)
        (Bound::Halves(-5), int(0), "fractional lo"),
        (int(0), int(10), "small"),
        (int(10), Bound::Halves(21), "fractional hi"), // [10, 10.5)
        (int(20), int(20), "empty"),
        (int(30), int(25), "reversed"),
        (int(p53), int(p53 + 2), "above 2^53"), // [2^53, 2^53 + 2)
        (int(p53 + 2), int(two63), "high"),     // [2^53 + 2, 2^63)
        (int(two63), Bound::PosInf, "above i64"),
        (int(5), int(7), "overlap: last wins"),
    ];
    let cmap = CustomColormap::intervals(
        spans
            .iter()
            .enumerate()
            .map(|(i, &(lo, hi, _))| (lo.to_f64(), hi.to_f64(), color(i))),
    )
    .unwrap();
    let oracle = |key: i64| {
        spans
            .iter()
            .enumerate()
            .rev()
            .find(|&(_, &(lo, hi, _))| lo.le_key(key) && !hi.le_key(key))
            .map_or(NONE, |(i, _)| color(i))
    };

    let keys = probes([-3, -2, 5, 6, 7, 9, 10, 11, 20, 25, 30, P53 + 2, -P53]);
    for &k in &keys {
        assert_eq!(cmap.color_at_i64(k), oracle(k), "color_at_i64({k})");
        if k.unsigned_abs() <= P53.unsigned_abs() {
            assert_eq!(cmap.color_at(k as f64), oracle(k), "color_at({k}.0)");
        }
    }

    // Spot checks of the oracle itself at the interesting boundaries.
    assert_eq!(cmap.color_at_i64(i64::MIN), color(1), "low includes -2^63");
    assert_eq!(cmap.color_at_i64(-P53 - 1), color(1));
    assert_eq!(cmap.color_at_i64(-P53), color(2));
    assert_eq!(cmap.color_at_i64(-3), color(2));
    assert_eq!(cmap.color_at_i64(-2), color(3), "-2 >= -2.5");
    assert_eq!(cmap.color_at_i64(6), color(11));
    assert_eq!(cmap.color_at_i64(10), color(5));
    assert_eq!(cmap.color_at_i64(11), NONE, "11 >= 10.5");
    assert_eq!(cmap.color_at_i64(20), NONE, "empty span");
    assert_eq!(cmap.color_at_i64(P53 + 1), color(8));
    assert_eq!(cmap.color_at_i64(P53 + 2), color(9));
    // Exact comparison: i64::MAX < 2^63, though `i64::MAX as f64 == 2^63`.
    assert_eq!(cmap.color_at_i64(i64::MAX), color(9));
    assert_eq!(cmap.color_at(i64::MAX as f64), color(10));
}

#[test]
fn intervals_with_infinite_and_out_of_range_bounds() {
    let open = CustomColormap::intervals([(0.0, f64::INFINITY, [1; 4])]).unwrap();
    assert_eq!(open.color_at_i64(i64::MAX), [1; 4]);
    assert_eq!(open.color_at_i64(0), [1; 4]);
    assert_eq!(open.color_at_i64(-1), NONE);
    assert_eq!(open.color_at_i64(i64::MIN), NONE);

    let all = CustomColormap::intervals([(f64::NEG_INFINITY, f64::INFINITY, [2; 4])]).unwrap();
    let huge = CustomColormap::intervals([(-1e300, 1e300, [3; 4])]).unwrap();
    let beyond = CustomColormap::intervals([
        (1e19, f64::INFINITY, [4; 4]),
        (f64::NEG_INFINITY, -1e19, [5; 4]),
        (f64::INFINITY, f64::INFINITY, [6; 4]),
        (f64::NEG_INFINITY, f64::NEG_INFINITY, [7; 4]),
    ])
    .unwrap();
    for k in probes([]) {
        assert_eq!(all.color_at_i64(k), [2; 4], "{k}");
        assert_eq!(huge.color_at_i64(k), [3; 4], "{k}");
        assert_eq!(beyond.color_at_i64(k), NONE, "{k}");
    }

    // Upper bound just below 2^63 (the largest f64 under it is 2^63 - 1024).
    let below = 2f64.powi(63) - 1024.0;
    let cmap = CustomColormap::intervals([(0.0, below, [8; 4])]).unwrap();
    assert_eq!(cmap.color_at_i64(i64::MAX - 1024), [8; 4]);
    assert_eq!(
        cmap.color_at_i64(i64::MAX - 1023),
        NONE,
        "== bound, excluded"
    );
    assert_eq!(cmap.color_at_i64(i64::MAX), NONE);
}

#[test]
fn linear_ramps_evaluate_at_the_nearest_f64_key() {
    for space in [ColormapSpace::Srgb, ColormapSpace::Oklab] {
        let ramp = CustomColormap::linear(
            [(-1000.0, [0, 0, 255, 255]), (1000.0, [255, 0, 0, 255])],
            space,
        )
        .unwrap();
        for k in probes([-1000, -500, 500, 1000]) {
            assert_eq!(ramp.color_at_i64(k), ramp.color_at(k as f64), "{space} {k}");
        }
    }
}
