//! Deterministic oracle for `ColorFormula::saturation` and `oklab` extreme-parameter stability.
//!
//! Reference:
//! - Analytical positive-infinite LCH saturation limit for a seeded sRGB sample, plus
//!   fixed 120-digit mpmath cases. Extreme finite saturations must reach the limit
//!   without producing `inf - inf = NaN -> 0`.
//! - OKLab radial linear-sRGB gamut clipping: `L >= 1.0` (including large finite values and
//!   `+inf`) must clip to white `[255, 255, 255]`, `L <= 0.0` to black `[0, 0, 0]`, and large
//!   finite chroma `(a, b)` at `L in (0, 1)` must stay on the exact asymptotic gamut boundary
//!   rather than overflowing `f32` cubing to `NaN -> [0, 0, 0]`.
//!
//! Seed: `202612130212` (SplitMix64).
//!
//! Replay:
//! ```text
//! cargo test --test color_space_overflow_oracle
//! cargo test --no-default-features --test color_space_overflow_oracle
//! ```

use cmaps::ColorFormula;
use cmaps::oklab::{LightnessPlan, oklab_to_srgb};

const SEED: u64 = 202612130212;

struct SplitMix64(u64);

impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn byte(&mut self) -> u8 {
        (self.next() >> 56) as u8
    }
}

/// Compute the sign of each diverging linear-sRGB channel without evaluating a
/// finite saturation. Black has zero chroma and stays black.
fn saturation_limit(rgb: [u8; 3]) -> [u8; 3] {
    if rgb == [0; 3] {
        return rgb;
    }
    let [r, g, b] = rgb.map(|byte| {
        let u = f64::from(byte) / 255.0;
        if u <= 0.04045 {
            u / 12.92
        } else {
            ((u + 0.055) / 1.055).powf(2.4)
        }
    });
    // D65 XYZ -> Lab. At fixed lightness and hue, the inverse Lab arguments
    // for X and Z are fy + s*dx and fy + s*dz, while Y stays constant.
    const XN: f64 = 0.95047;
    const ZN: f64 = 1.08883;
    let f = |t: f64| {
        if t > 216.0 / 24389.0 {
            t.cbrt()
        } else {
            (24389.0 / 27.0 * t + 16.0) / 116.0
        }
    };
    let fy = f(0.2126729 * r + 0.7151522 * g + 0.0721750 * b);
    let dx = f((0.4124564 * r + 0.3575761 * g + 0.1804375 * b) / XN) - fy;
    let dz = f((0.0193339 * r + 0.1191920 * g + 0.9503041 * b) / ZN) - fy;

    // Positive directions grow cubically and dominate any linear branch.
    // Otherwise both branches are linear with the same positive scale factor.
    let [x, z] = if dx > 0.0 || dz > 0.0 {
        [dx, dz].map(|d| d.max(0.0).powi(3))
    } else {
        [dx, dz]
    };
    let (x, z) = (XN * x, ZN * z);
    [
        3.2404542 * x - 0.4985314 * z,
        -0.9692660 * x + 0.0415560 * z,
        0.0556434 * x + 1.0572252 * z,
    ]
    .map(|leading| {
        assert!(leading.abs() > 0.0, "no dominant term for {rgb:?}");
        if leading > 0.0 { 255 } else { 0 }
    })
}

#[test]
fn lch_saturation_large_finite_matches_asymptotic_limit() {
    // Ground-truth 120-digit mpmath asymptotic limits for canonical sRGB corners/samples.
    let mpmath_cases: [([u8; 3], [u8; 3]); 8] = [
        ([0, 0, 0], [0, 0, 0]),
        ([255, 0, 0], [255, 0, 255]),
        ([0, 255, 0], [0, 255, 0]),
        ([0, 0, 255], [0, 255, 255]),
        ([0, 0, 17], [0, 255, 255]),
        ([128, 64, 192], [0, 255, 255]),
        ([255, 255, 254], [255, 255, 0]),
        ([1, 0, 0], [255, 0, 255]),
    ];

    for (rgb, expected) in mpmath_cases {
        assert_eq!(saturation_limit(rgb), expected, "reference for {rgb:?}");
    }

    let mut rng = SplitMix64(SEED);
    let colors: Vec<[u8; 3]> = (0..512)
        .map(|_| [rng.byte(), rng.byte(), rng.byte()])
        .collect();
    let limits: Vec<_> = colors.iter().copied().map(saturation_limit).collect();

    for sat in [1e50, 1e80, 1e103, 1e110, 1e150, 1e307, f64::MAX] {
        let f = ColorFormula::saturation(sat).unwrap();
        for (rgb, expected) in mpmath_cases {
            assert_eq!(f.apply(rgb), expected, "sat={sat:e} rgb={rgb:?}");
        }
        let mut buf = colors.clone();
        f.apply_rgb(&mut buf);
        for ((&rgb, &expected), got) in colors.iter().zip(&limits).zip(buf) {
            assert_eq!(f.apply(rgb), expected, "apply sat={sat:e} rgb={rgb:?}");
            assert_eq!(got, expected, "apply_rgb sat={sat:e} rgb={rgb:?}");
        }
    }
}

#[test]
fn oklab_extreme_lightness_and_chroma_do_not_overflow_to_black() {
    let mut rng = SplitMix64(SEED ^ 0xA5A5_5A5A_1234_5678);
    let mut failures = Vec::new();
    let mut total = 0usize;

    // 1. LightnessPlan::with_lightness for large positive / negative / infinite lightness.
    for _ in 0..64 {
        let rgb = [rng.byte(), rng.byte(), rng.byte()];
        let plan = LightnessPlan::new(rgb);
        for &l in &[1.0f32, 1.5, 1e6, 1e20, f32::MAX, f32::INFINITY] {
            total += 1;
            let got = plan.with_lightness(l);
            if got != [255, 255, 255] {
                failures.push(format!(
                    "plan({rgb:?}).with_lightness({l:e}): expected [255,255,255], got {got:?}"
                ));
            }
        }
        for &l in &[0.0f32, -0.5, -1e6, -1e20, f32::MIN, f32::NEG_INFINITY] {
            total += 1;
            let got = plan.with_lightness(l);
            if got != [0, 0, 0] {
                failures.push(format!(
                    "plan({rgb:?}).with_lightness({l:e}): expected [0,0,0], got {got:?}"
                ));
            }
        }
    }

    // 2. oklab_to_srgb with large finite chroma at L = 0.5: must match the asymptotic direction
    //    (scale = 1e4, well inside f32 cubing range) rather than overflowing to [0, 0, 0].
    let dirs: [(f32, f32); 8] = [
        (1.0, 0.0),
        (-1.0, 0.0),
        (0.0, 1.0),
        (0.0, -1.0),
        (1.0, 1.0),
        (1.0, -1.0),
        (-1.0, 1.0),
        (-1.0, -1.0),
    ];
    for &(da, db) in &dirs {
        let expected = oklab_to_srgb([0.5, da * 1e4, db * 1e4]);
        for &scale in &[1e13f32, 1e20, 1e35] {
            total += 1;
            let got = oklab_to_srgb([0.5, da * scale, db * scale]);
            if got != expected {
                failures.push(format!(
                    "oklab_to_srgb([0.5, {da}*{scale:e}, {db}*{scale:e}]): expected {expected:?}, got {got:?}"
                ));
            }
        }
    }

    assert!(
        failures.is_empty(),
        "OKLab extreme oracle failed {}/{total} cases; first 5:\n{}",
        failures.len(),
        failures
            .iter()
            .take(5)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[test]
fn seeded_interior_stops_return_exact_rgba_in_oklab_and_srgb() {
    use cmaps::{ColormapSpace, CustomColormap};

    let mut rng = SplitMix64(SEED ^ 0x1357_9BDF_2468_ACE0);
    let mut failures = Vec::new();
    let mut total = 0usize;

    for _ in 0..100 {
        let n_stops = 3 + ((rng.next() as usize) % 6);
        let mut stops = Vec::with_capacity(n_stops);
        let mut key = -100.0 + f64::from(rng.byte());
        for _ in 0..n_stops {
            let rgba = [rng.byte(), rng.byte(), rng.byte(), rng.byte()];
            stops.push((key, rgba));
            key += 1.0 + f64::from(rng.byte()) * 0.25;
        }
        for space in [ColormapSpace::Oklab, ColormapSpace::Srgb] {
            let cm = CustomColormap::linear(stops.clone(), space).unwrap();
            for &(k, want) in &stops {
                total += 1;
                let got = cm.color_at(k);
                if got != want {
                    failures.push(format!(
                        "{space:?} stop key={k}: expected {want:?}, got {got:?}"
                    ));
                }
            }
        }
    }

    assert!(
        failures.is_empty(),
        "interior-stop exactness oracle failed {}/{total} cases; first 5:\n{}",
        failures.len(),
        failures
            .iter()
            .take(5)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}
