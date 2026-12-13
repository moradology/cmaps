//! Deterministic oracle for `ColorFormula::saturation` and `oklab` extreme-parameter stability.
//!
//! Reference:
//! - Exact CIE XYZ (D65) -> Lab -> LCH chroma scaling (verified at 120-digit precision with
//!   `mpmath`: for every `[r, g, b]` in `0..=255`, `sat >= 1e50` reaches the exact asymptotic
//!   `{0, 255}` channel limit and must remain invariant across `1e50..=f64::MAX`, never producing
//!   `inf - inf = NaN -> 0`).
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

#[test]
fn lch_saturation_large_finite_matches_asymptotic_limit() {
    // Ground-truth 120-digit mpmath asymptotic limits for canonical sRGB corners/samples.
    let mpmath_cases: [([u8; 3], [u8; 3]); 7] = [
        ([255, 0, 0], [255, 0, 255]),
        ([0, 255, 0], [0, 255, 0]),
        ([0, 0, 255], [0, 255, 255]),
        ([0, 0, 17], [0, 255, 255]),
        ([128, 64, 192], [0, 255, 255]),
        ([255, 255, 254], [255, 255, 0]),
        ([1, 0, 0], [255, 0, 255]),
    ];

    let extreme_sats = [1e103, 1e110, 1e150, 1e307, f64::MAX];
    let mut mpmath_failures = Vec::new();
    let mut mpmath_total = 0usize;
    for &sat in &extreme_sats {
        let f = ColorFormula::saturation(sat).expect("finite non-negative saturation");
        for &(rgb, expected) in &mpmath_cases {
            mpmath_total += 1;
            let got = f.apply(rgb);
            if got != expected {
                mpmath_failures.push(format!(
                    "sat={sat:e} rgb={rgb:?}: expected {expected:?}, got {got:?}"
                ));
            }
        }
    }

    // Seeded 512-color sweep across extreme saturation values, compared against the finite
    // asymptotic reference at `1e50` (confirmed identical to `1e80`).
    let mut rng = SplitMix64(SEED);
    let colors: Vec<[u8; 3]> = (0..512)
        .map(|_| [rng.byte(), rng.byte(), rng.byte()])
        .collect();
    let f_ref50 = ColorFormula::saturation(1e50).unwrap();
    let f_ref80 = ColorFormula::saturation(1e80).unwrap();
    for &rgb in &colors {
        assert_eq!(
            f_ref50.apply(rgb),
            f_ref80.apply(rgb),
            "asymptotic reference not converged for {rgb:?}"
        );
    }

    let mut seeded_failures = 0usize;
    let mut seeded_total = 0usize;
    let mut first_failure = None;
    for &sat in &extreme_sats {
        let f = ColorFormula::saturation(sat).unwrap();
        let mut buf = colors.clone();
        f.apply_rgb(&mut buf);
        for (&rgb, &got) in colors.iter().zip(&buf) {
            seeded_total += 1;
            let expected = f_ref50.apply(rgb);
            if got != expected {
                seeded_failures += 1;
                if first_failure.is_none() {
                    first_failure = Some((sat, rgb, expected, got));
                }
            }
        }
    }

    assert!(
        mpmath_failures.is_empty() && seeded_failures == 0,
        "LCH saturation overflow oracle: mpmath {}/{mpmath_total} failed, seeded {seeded_failures}/{seeded_total} failed (first={first_failure:?}); mpmath first 5:\n{}",
        mpmath_failures.len(),
        mpmath_failures
            .iter()
            .take(5)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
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
