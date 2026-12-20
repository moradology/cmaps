//! Differential oracle against `rio_tiler.colormap.apply_cmap` (rio-tiler 9.4.14,
//! color-operations 0.4.0).
//!
//! The expectations live in `tests/data/apply_cmap_oracle.txt`, recorded by
//! `scripts/gen_apply_cmap_oracle.py` (which CI re-runs and diffs). Replaying them needs
//! neither Python nor network.
//!
//! Intentional divergences from the reference, all documented here:
//! * With the default `Rounding::Nearest`, rescaled indices round half up instead of
//!   truncating like rio-tiler's uint8 cast (`Rounding::Truncate` / `TruncateF32` match it).
//! * `color_at_rescaled` keeps NaN transparent; rio-tiler casts an unmasked NaN to byte 0.
//! * Reversed ranges (`min > max`) are a reversed scale; rio-tiler's `numpy.clip` maps every
//!   value to `max`, so byte 255. Ranges whose span overflows `f64` still scale here.
//! * Linear ramps interpolate in `f32` with the ratio computed in `f64` (halving the operands
//!   when the span overflows), so a result may differ from the exact-rational reference by one
//!   least-significant bit. rio-tiler itself has no linear primitive (TiTiler builds it with
//!   float32 numpy), and the reference's midpoint for extreme finite stops is exact where
//!   float32 arithmetic would overflow to NaN.
//! * Discrete keys are `i64`; keys that are fractional, NaN, infinite or beyond `i64` have no
//!   class and decode to transparent black, which is what numpy's `data == k` does too.
//! * Empty and reversed intervals are rejected here. rio-tiler lets them match nothing.
#![cfg(feature = "catalog")]

use cmaps::{ColormapName, ColormapSpace, CustomColormap, Rescale, Rounding};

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

/// `key:rrggbbaa,...` discrete entries.
fn discrete_entries(s: &str) -> impl Iterator<Item = (i64, [u8; 4])> + Clone + '_ {
    s.split(',').map(|e| {
        let (k, c) = e.split_once(':').unwrap();
        (k.parse().unwrap(), rgba(c))
    })
}

/// `lo:hi:rrggbbaa,...` interval spans.
fn interval_spans(s: &str) -> impl Iterator<Item = (f64, f64, [u8; 4])> + Clone + '_ {
    s.split(',').map(|e| {
        let mut f = e.split(':');
        let lo = f.next().unwrap().parse().unwrap();
        let hi = f.next().unwrap().parse().unwrap();
        (lo, hi, rgba(f.next().unwrap()))
    })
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
            assert_eq!(lut.rgba_at(i as u8), *want, "{name} index {i}");
            assert_eq!(lut.rgb_table()[i], want[..3], "{name} rgb {i}");
        }
    }
}

#[test]
fn discrete_maps_match_apply_cmap_including_nodata_keys() {
    let cases = cases("discrete");
    assert!(!cases.is_empty());
    for case in cases {
        let cmap = CustomColormap::discrete(discrete_entries(case[0])).unwrap();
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
        let spans = interval_spans(case[0]);
        if spans.clone().any(|(lo, hi, _)| lo >= hi) {
            assert_eq!(
                CustomColormap::intervals(spans).unwrap_err().kind(),
                cmaps::ColormapErrorKind::InvalidEntry
            );
            continue;
        }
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

/// TiTiler's `rescale` then `colormap` (rio-tiler's real `ImageData.rescale` and `apply_cmap`):
/// `Rounding::Truncate` for float64 rasters, `Rounding::TruncateF32` for float32 ones.
#[test]
fn truncating_rescale_matches_the_rio_tiler_pipeline() {
    let cases = cases("pipeline");
    assert!(!cases.is_empty());
    for case in cases {
        let [dtype, range, map] = case[0].splitn(3, ' ').collect::<Vec<_>>()[..] else {
            panic!("bad case {}", case[0]);
        };
        let rounding = match dtype {
            "float64" => Rounding::Truncate,
            "float32" => Rounding::TruncateF32,
            _ => panic!("unknown dtype {dtype}"),
        };
        let (lo, hi) = range.split_once(',').unwrap();
        let r = Rescale::new(lo.parse().unwrap(), hi.parse().unwrap()).with_rounding(rounding);
        let probes = floats(case[1]);
        let bytes = case[2].split(',').map(|b| b.parse::<u8>().unwrap());
        let want = rgba_list(case[3]);
        assert_eq!(probes.len(), want.len());
        for (&p, byte) in probes.iter().zip(bytes) {
            assert_eq!(r.to_index(p), byte, "{} value {p:e}", case[0]);
        }
        // Float32 probes are exact `f32`s, so the batch APIs see the same rasters.
        let src: Vec<f32> = probes.iter().map(|&p| p as f32).collect();
        let (kind, entries) = map.split_once(':').unwrap();
        if kind == "named" {
            let lut = entries.parse::<ColormapName>().unwrap().lut();
            let mut batch = vec![0; 4 * src.len()];
            lut.apply_f32(&src, r, &mut batch);
            for (i, (&p, want)) in probes.iter().zip(want).enumerate() {
                assert_eq!(lut.rgba_at(r.to_index(p)), want, "{} value {p:e}", case[0]);
                if dtype == "float32" && p.is_finite() {
                    assert_eq!(batch[4 * i..4 * i + 4], want, "{} batch {p:e}", case[0]);
                }
            }
            continue;
        }
        let cmap = match kind {
            "discrete" => CustomColormap::discrete(discrete_entries(entries)),
            "intervals" => CustomColormap::intervals(interval_spans(entries)),
            _ => panic!("unknown map {map}"),
        }
        .unwrap();
        let mut batch = vec![[0; 4]; src.len()];
        cmap.apply_f32_rescaled(&src, r, &mut batch);
        for ((&p, want), got) in probes.iter().zip(want).zip(batch) {
            let want = if p.is_nan() { [0; 4] } else { want };
            assert_eq!(
                cmap.color_at_rescaled(p, r),
                want,
                "{} value {p:e}",
                case[0]
            );
            if dtype == "float32" {
                assert_eq!(got, want, "{} batch {p:e}", case[0]);
            }
        }
    }
}

/// Regression for #65 at integer byte coordinates.
#[test]
fn rescale_preserves_integer_byte_coordinates_65() {
    let r = Rescale::new(0.0, 1.0);
    for k in 0..=255u8 {
        let v = f64::from(k) / 255.0;
        assert_eq!(
            r.to_index(v),
            k,
            "rio_tiler.utils.linear_rescale((0, 1)) maps {k}/255.0 to {k}"
        );
        assert_eq!(r.to_byte(v), f64::from(k));
    }
    assert_eq!(r.to_byte(0.6), 153.0);
    assert_eq!(r.to_index(0.6), 153);
    assert_eq!(Rescale::new(-1.0, 2.0).to_index(1.0_f64.next_down()), 170);
}

/// Regression oracle for #45: `Lut2d::lookup` must not double-round `f32 * 255.0` onto
/// half-cell boundaries (127/255 boundaries affected; `0.5039215683937073_f32` -> cell 128).
#[test]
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
fn color_formula_sigmoidal_negative_80_endpoint_parity_46() {
    let formula = "sigmoidal rgb -80 0.5"
        .parse::<cmaps::ColorFormula>()
        .unwrap();
    let got = formula.apply([255, 255, 255]);
    assert_eq!(
        got,
        [0, 0, 0],
        "color-operations 0.4.0 + NumPy maps input 255 under `sigmoidal rgb -80 0.5` to 0, got {got:?}"
    );
}
