//! Differential oracle against `rio_tiler.colormap.apply_cmap` (rio-tiler 9.4.14,
//! color-operations 0.4.0).
//!
//! The expectations live in `tests/data/apply_cmap_oracle.txt`, recorded by
//! `scripts/gen_apply_cmap_oracle.py` (which CI re-runs and diffs). Replaying them needs
//! neither Python nor network.
//!
//! Intentional divergences from the reference, all documented here:
//! * Linear ramps interpolate in `f32` with the ratio computed in `f64` (halving the operands
//!   when the span overflows), so a result may differ from the exact-rational reference by one
//!   least-significant bit. rio-tiler itself has no linear primitive (TiTiler builds it with
//!   float32 numpy), and the reference's midpoint for extreme finite stops is exact where
//!   float32 arithmetic would overflow to NaN.
//! * Discrete keys are `i64`; keys that are fractional, NaN, infinite or beyond `i64` have no
//!   class and decode to transparent black, which is what numpy's `data == k` does too.
#![cfg(feature = "catalog")]

use cmaps::{ColormapName, ColormapSpace, CustomColormap, Rescale};

const ORACLE: &str = include_str!("data/apply_cmap_oracle.txt");

fn rgba(hex: &str) -> [u8; 4] {
    let b: Vec<u8> = (0..8)
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect();
    b.try_into().unwrap()
}

fn rgba_list(hex: &str) -> Vec<[u8; 4]> {
    (0..hex.len())
        .step_by(8)
        .map(|i| rgba(&hex[i..i + 8]))
        .collect()
}

fn floats(s: &str) -> Vec<f64> {
    s.split(',').map(|p| p.parse().unwrap()).collect()
}

/// `(kind, [field, ...])` for every case line.
fn cases(kind: &str) -> Vec<Vec<&'static str>> {
    ORACLE
        .lines()
        .filter_map(|l| l.strip_prefix(kind)?.strip_prefix(' '))
        .map(|rest| rest.split('|').collect())
        .collect()
}

#[test]
fn every_named_colormap_matches_apply_cmap_on_all_256_indices() {
    let named = cases("named");
    assert_eq!(named.len(), ColormapName::CATALOG.len(), "catalog size");
    for case in named {
        let name: ColormapName = case[0].parse().unwrap();
        let want = rgba_list(case[1]);
        assert_eq!(want.len(), 256);
        let lut = name.lut();
        for (i, want) in want.iter().enumerate() {
            assert_eq!(lut.rgba(i as u8), *want, "{name} index {i}");
            assert_eq!(lut.rgb()[i], want[..3], "{name} rgb {i}");
        }
    }
}

#[test]
fn discrete_maps_match_apply_cmap_including_nodata_keys() {
    let cases = cases("discrete");
    assert!(!cases.is_empty());
    for case in cases {
        let entries = case[0].split(',').map(|e| {
            let (k, c) = e.split_once(':').unwrap();
            (k.parse::<i64>().unwrap(), rgba(c))
        });
        let cmap = CustomColormap::discrete(entries).unwrap();
        for (p, want) in floats(case[1]).into_iter().zip(rgba_list(case[2])) {
            assert_eq!(cmap.color_at(p), want, "discrete {} key {p:e}", case[0]);
        }
    }
}

#[test]
fn interval_maps_match_apply_cmap() {
    let cases = cases("intervals");
    assert!(!cases.is_empty());
    for case in cases {
        let spans = case[0].split(',').map(|e| {
            let mut f = e.split(':');
            let lo = f.next().unwrap().parse::<f64>().unwrap();
            let hi = f.next().unwrap().parse::<f64>().unwrap();
            (lo, hi, rgba(f.next().unwrap()))
        });
        let cmap = CustomColormap::intervals(spans).unwrap();
        for (p, want) in floats(case[1]).into_iter().zip(rgba_list(case[2])) {
            assert_eq!(cmap.color_at(p), want, "intervals {} value {p:e}", case[0]);
        }
    }
}

#[test]
fn linear_ramps_match_the_exact_reference_within_one_lsb() {
    let cases = cases("linear");
    assert!(!cases.is_empty());
    for case in cases {
        let stops = case[0].split(',').map(|e| {
            let (k, c) = e.split_once(':').unwrap();
            (k.parse::<f64>().unwrap(), rgba(c))
        });
        let cmap = CustomColormap::linear(stops, ColormapSpace::Srgb).unwrap();
        for (p, want) in floats(case[1]).into_iter().zip(rgba_list(case[2])) {
            let got = cmap.color_at(p);
            for ch in 0..4 {
                assert!(
                    got[ch].abs_diff(want[ch]) <= 1,
                    "linear {} key {p:e}: got {got:?}, want {want:?}",
                    case[0]
                );
            }
        }
    }
}

#[test]
fn rescale_matches_the_exact_reference_index_for_index() {
    let cases = cases("rescale");
    assert!(!cases.is_empty());
    for case in cases {
        let (lo, hi) = case[0].split_once(',').unwrap();
        let r = Rescale::new(lo.parse().unwrap(), hi.parse().unwrap());
        let want: Vec<u8> = case[2].split(',').map(|v| v.parse().unwrap()).collect();
        for (p, want) in floats(case[1]).into_iter().zip(want) {
            assert_eq!(r.to_index(p), want, "rescale {} value {p:e}", case[0]);
        }
    }
}
