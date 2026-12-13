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

/// Regression oracle for #39: `Rescale::to_index` must not prematurely select index 255
/// for strictly interior values or round interior boundary neighbors upward (e.g. `(-1, 2)`
/// at `1.0_f64.next_down()` -> exact `169`, currently `170`).
#[test]
#[ignore = "tracks #39: Rescale::to_index boundary rounding discrepancy"]
fn rescale_interior_boundary_matches_exact_rational_39() {
    let r = Rescale::new(-1.0, 2.0);
    let v = 1.0_f64.next_down();
    assert_eq!(
        r.to_index(v),
        169,
        "exact rational truncation of (v+1)/3*255 is 169"
    );
}

/// Regression oracle for #44: JSON decimal interval bounds must round-trip identically to
/// Rust `str::parse::<f64>()` (`serde_json` `float_roundtrip`), without 1-ULP shift.
#[cfg(feature = "json")]
#[test]
#[ignore = "tracks #44: serde_json without float_roundtrip double-rounds JSON interval bounds"]
fn json_interval_lower_bound_no_double_rounding_44() {
    let lo = "0.17099999999999999".parse::<f64>().unwrap();
    let cmap = cmaps::CustomColormap::from_json(
        r##"[[[0.17099999999999999,1],"#ff0000"]]"##,
        cmaps::JsonKind::Discrete,
    )
    .unwrap();
    assert_eq!(cmap.color_at(lo), [255, 0, 0, 255]);
}

/// Regression oracle for #45: `Lut2d::lookup` must not double-round `f32 * 255.0` onto
/// half-cell boundaries (127/255 boundaries affected; `0.5039215683937073_f32` -> cell 128).
#[test]
#[ignore = "tracks #45: Lut2d::lookup double-rounds f32 * 255.0 at half-cell boundaries"]
#[allow(clippy::excessive_precision)]
fn bivariate_lut2d_lookup_half_cell_boundary_45() {
    let lut = cmaps::Lut2d::from_corners([[0; 3], [255; 3], [0; 3], [255; 3]]);
    let x = 0.5039215683937073_f32;
    assert_ne!(lut.at(128, 0), lut.at(129, 0));
    assert_eq!(lut.lookup(x, 0.0), lut.at(128, 0));
}

/// Regression oracle for #37: `oklab_to_srgb` must not collapse extreme finite chroma
/// (`|b| > 2.635e38`) to neutral gray when `ab_to_lms_offsets` overflows `f32`.
#[test]
#[ignore = "tracks #37: oklab_to_srgb collapses extreme finite chroma to neutral gray"]
fn oklab_extreme_finite_chroma_preserves_hue_37() {
    let rgb = cmaps::oklab::oklab_to_srgb([0.6, 0.0, 3.0e38_f32]);
    assert!(
        rgb[0] != rgb[1] || rgb[1] != rgb[2],
        "extreme finite +b chroma must not collapse to neutral gray: {rgb:?}"
    );
}

/// Regression oracle for #46: negative sigmoidal contrast (`<= -80`, e.g. `sigmoidal rgb -80 0.5`)
/// cancels `inner` to `0.0` at `x = 1.0`, returning `+inf` -> `255` instead of matching
/// `color-operations 0.4.0` + NumPy (`0`).
#[test]
#[ignore = "tracks #46: negative sigmoidal contrast <= -80 cancels inner to 0.0 at x=1.0, diverging from color-operations"]
fn color_formula_sigmoidal_negative_80_endpoint_parity_46() {
    let formula = cmaps::ColorFormula::parse("sigmoidal rgb -80 0.5").unwrap();
    let got = formula.apply([255, 255, 255]);
    assert_eq!(
        got,
        [0, 0, 0],
        "color-operations 0.4.0 + NumPy maps input 255 under `sigmoidal rgb -80 0.5` to 0, got {got:?}"
    );
}
