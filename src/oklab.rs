//! Shared OKLab colour math (Björn Ottosson's OKLab) with radial linear-sRGB gamut clipping.
//!
//! Used by perceptual linear colormaps ([`crate::ColormapSpace::Oklab`]) and exposed for
//! callers that want to interpolate colours in OKLab, or relight a colour (hillshading) with
//! [`LightnessPlan`], themselves.

use crate::srgb::srgb_to_linear_f64;

/// Linear value of an sRGB byte, narrowed from the shared double-precision table.
#[inline(always)]
fn srgb_byte_to_linear(byte: u8) -> f32 {
    srgb_to_linear_f64()[usize::from(byte)] as f32
}

/// Exact gather-free linear `[0, 1]` -> sRGB `u8` encoder.
///
/// Uses the exact linear toe for `c <= 0.0031308`. Above the toe, evaluates a degree-5 Chebyshev
/// polynomial in `t = c.sqrt().sqrt()` (`c^(1/4)`) approximating `255 * (1.055 * t^(5/3) - 0.055)`
/// with max error `< 0.00235` byte across all 70.4M nonlinear `f32` inputs in `[0.0031308, 1.0]`.
/// When `a = P(t) + 0.5` is more than `1/256` away from an integer boundary (~99.2% of floats),
/// truncation is guaranteed 0-LSB identical to the exact `powf(1/2.4)` encoder; otherwise falls
/// back to the exact `powf` formula.
#[cold]
#[inline(never)]
fn linear_to_srgb_ch_exact(c: f32) -> u8 {
    let s = 1.055 * c.powf(1.0 / 2.4) - 0.055;
    (s * 255.0 + 0.5).clamp(0.0, 255.0) as u8
}

#[inline(always)]
#[allow(clippy::excessive_precision)]
fn linear_to_srgb_ch(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.0031308 {
        return (c * (12.92 * 255.0) + 0.5).clamp(0.0, 255.0) as u8;
    }
    let t = c.sqrt().sqrt();
    let p = ((((-16.134_857_177_7 * t + 69.987_907_409_7) * t - 142.735_229_492_2) * t
        + 317.617_462_158_2)
        * t
        + 41.968_143_463_1)
        * t
        - 15.704_491_615_3;
    let a = p + 0.5;
    if (a - a.round()).abs() > (1.0 / 256.0) {
        a.clamp(0.0, 255.0) as u8
    } else {
        linear_to_srgb_ch_exact(c)
    }
}

/// Fast cube root for `x` in `[0, 1]` (OKLab LMS domain) using IEEE-754 bit-level initial guess +
/// 2 Halley iterations (<= 4 ULPs vs `powf(1/3)` across all 256^3 sRGB triples, zero `libm::powf`).
#[inline(always)]
fn fast_cbrt_nonneg_f32(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut y = f32::from_bits(x.to_bits() / 3 + 0x2a51_7d47);
    let y3 = y * y * y;
    y *= (y3 + 2.0 * x) / (2.0 * y3 + x);
    let y3 = y * y * y;
    y * ((y3 + 2.0 * x) / (2.0 * y3 + x))
}

/// Convert sRGB bytes to OKLab `[L, a, b]`.
#[inline(always)]
#[allow(clippy::excessive_precision)]
pub fn srgb_to_oklab(rgb: [u8; 3]) -> [f32; 3] {
    let lr = srgb_byte_to_linear(rgb[0]);
    let lg = srgb_byte_to_linear(rgb[1]);
    let lb = srgb_byte_to_linear(rgb[2]);

    let l_ = fast_cbrt_nonneg_f32(0.4122214708 * lr + 0.5363325363 * lg + 0.0514459929 * lb);
    let m_ = fast_cbrt_nonneg_f32(0.2119034982 * lr + 0.6806995451 * lg + 0.1073969566 * lb);
    let s_ = fast_cbrt_nonneg_f32(0.0883024619 * lr + 0.2817188376 * lg + 0.6299787005 * lb);

    [
        0.2104542553 * l_ + 0.7936177850 * m_ - 0.0040720468 * s_,
        1.9779984951 * l_ - 2.4285922050 * m_ + 0.4505937099 * s_,
        0.0259040371 * l_ + 0.7827717662 * m_ - 0.8086757660 * s_,
    ]
}

/// Pre-multiply OKLab `(a, b)` into the `(dl, dm, ds)` LMS offsets used by [`oklab_plan_to_srgb`].
#[inline(always)]
#[allow(clippy::excessive_precision)]
fn ab_to_lms_offsets(a: f32, b: f32) -> [f32; 3] {
    [
        0.3963377774 * a + 0.2158037573 * b,
        -0.1055613458 * a - 0.0638541728 * b,
        -0.0894841775 * a - 1.2914855480 * b,
    ]
}

/// Cold fallback when large finite OKLab chroma `(dl, dm, ds)` overflows `f32` cubing:
/// normalize `(dl, dm, ds)` to unit scale so `(l_p^3, m_p^3, s_p^3)` gives the exact asymptotic
/// direction and intersect the ray from `(g_gray, g_gray, g_gray)` with `[0, 1]^3`.
#[cold]
#[inline(never)]
#[allow(clippy::excessive_precision)]
fn oklab_overflow_to_srgb(g_gray: f32, dl: f32, dm: f32, ds: f32) -> [u8; 3] {
    if !(dl.is_finite() && dm.is_finite() && ds.is_finite()) {
        let g = linear_to_srgb_ch(g_gray);
        return [g, g, g];
    }
    let scale = dl.abs().max(dm.abs()).max(ds.abs());
    if scale == 0.0 {
        let g = linear_to_srgb_ch(g_gray);
        return [g, g, g];
    }
    let l_p = dl / scale;
    let m_p = dm / scale;
    let s_p = ds / scale;
    let l3 = l_p * l_p * l_p;
    let m3 = m_p * m_p * m_p;
    let s3 = s_p * s_p * s_p;
    let dr = 4.0767416621 * l3 - 3.3077115913 * m3 + 0.2309699292 * s3;
    let dg = -1.2684380046 * l3 + 2.6097574011 * m3 - 0.3413193965 * s3;
    let db = -0.0041960863 * l3 - 0.7034186147 * m3 + 1.7076147010 * s3;
    let mut t = f32::INFINITY;
    for d in [dr, dg, db] {
        if d < 0.0 {
            t = t.min(g_gray / (-d));
        } else if d > 0.0 {
            t = t.min((1.0 - g_gray) / d);
        }
    }
    if !t.is_finite() {
        t = 0.0;
    }
    [
        linear_to_srgb_ch(g_gray + t * dr),
        linear_to_srgb_ch(g_gray + t * dg),
        linear_to_srgb_ch(g_gray + t * db),
    ]
}

/// Reconstruct sRGB from a modulated OKLab lightness `l_new` and pre-multiplied `(dl, dm, ds)`
/// chroma offsets, with smooth radial linear-sRGB gamut preservation.
#[inline(always)]
#[allow(clippy::excessive_precision)]
fn oklab_plan_to_srgb(l_new: f32, dl: f32, dm: f32, ds: f32) -> [u8; 3] {
    if l_new <= 0.0 || l_new.is_nan() {
        return [0, 0, 0];
    }
    if l_new >= 1.0 {
        return [255, 255, 255];
    }

    let l_p = l_new + dl;
    let m_p = l_new + dm;
    let s_p = l_new + ds;

    let l3 = l_p * l_p * l_p;
    let m3 = m_p * m_p * m_p;
    let s3 = s_p * s_p * s_p;

    let mut or = 4.0767416621 * l3 - 3.3077115913 * m3 + 0.2309699292 * s3;
    let mut og = -1.2684380046 * l3 + 2.6097574011 * m3 - 0.3413193965 * s3;
    let mut ob = -0.0041960863 * l3 - 0.7034186147 * m3 + 1.7076147010 * s3;

    // Radial linear-sRGB gamut clip toward neutral gray at the target lightness L'.
    // Only min(r,g,b) can tighten the lower face (< 0) and only max(r,g,b) can tighten (> 1).
    let g_gray = (l_new * l_new * l_new).clamp(0.0, 1.0);
    if !or.is_finite() || !og.is_finite() || !ob.is_finite() {
        return oklab_overflow_to_srgb(g_gray, dl, dm, ds);
    }
    let mut t = 1.0f32;
    let c_min = or.min(og).min(ob);
    if c_min < 0.0 {
        t = t.min(g_gray / (g_gray - c_min).max(1e-6));
    }
    let c_max = or.max(og).max(ob);
    if c_max > 1.0 {
        t = t.min((1.0 - g_gray) / (c_max - g_gray).max(1e-6));
    }
    if t < 1.0 {
        let t = t.max(0.0);
        or = g_gray + t * (or - g_gray);
        og = g_gray + t * (og - g_gray);
        ob = g_gray + t * (ob - g_gray);
    }

    [
        linear_to_srgb_ch(or),
        linear_to_srgb_ch(og),
        linear_to_srgb_ch(ob),
    ]
}

/// Cold fallback when extreme finite OKLab `(a, b)` overflows `ab_to_lms_offsets` in `f32`:
/// normalize `(a, b)` to unit max-norm first so the asymptotic chromatic direction is preserved
/// instead of collapsing to neutral gray.
#[cold]
#[inline(never)]
fn oklab_extreme_ab_to_srgb(l_new: f32, a: f32, b: f32) -> [u8; 3] {
    if l_new <= 0.0 || l_new.is_nan() {
        return [0, 0, 0];
    }
    if l_new >= 1.0 {
        return [255, 255, 255];
    }
    let ab_scale = a.abs().max(b.abs());
    let [dl, dm, ds] = ab_to_lms_offsets(a / ab_scale, b / ab_scale);
    let g_gray = (l_new * l_new * l_new).clamp(0.0, 1.0);
    oklab_overflow_to_srgb(g_gray, dl, dm, ds)
}

/// Convert OKLab `[L, a, b]` to gamut-clipped sRGB bytes.
#[inline(always)]
pub fn oklab_to_srgb(lab: [f32; 3]) -> [u8; 3] {
    let [l, a, b] = lab;
    let [dl, dm, ds] = ab_to_lms_offsets(a, b);
    if !(dl.is_finite() && dm.is_finite() && ds.is_finite()) && a.is_finite() && b.is_finite() {
        return oklab_extreme_ab_to_srgb(l, a, b);
    }
    oklab_plan_to_srgb(l, dl, dm, ds)
}

/// A colour's OKLab chroma held fixed while its lightness varies: the conversion work that
/// does not depend on lightness is done once in [`LightnessPlan::new`], so relighting a colour
/// many times (hillshading a colormapped DEM, for example) is cheap.
///
/// ```
/// use cmaps::oklab::{LightnessPlan, srgb_to_oklab};
///
/// let plan = LightnessPlan::new([200, 80, 40]);
/// let darker = plan.with_lightness(plan.lightness() * 0.6);
/// assert!(srgb_to_oklab(darker)[0] < plan.lightness());
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightnessPlan {
    dl: f32,
    dm: f32,
    ds: f32,
    l: f32,
}

impl LightnessPlan {
    /// Plan for relighting the sRGB colour `rgb`.
    #[inline(always)]
    pub fn new(rgb: [u8; 3]) -> Self {
        let [l, a, b] = srgb_to_oklab(rgb);
        let [dl, dm, ds] = ab_to_lms_offsets(a, b);
        Self { dl, dm, ds, l }
    }

    /// The colour's own OKLab lightness `L` (`0.0` black to `1.0` white).
    #[inline(always)]
    pub const fn lightness(&self) -> f32 {
        self.l
    }

    /// Pre-multiplied `(dl, dm, ds)` LMS chroma offsets, for SIMD relighting kernels that
    /// compute `L_new + (dl, dm, ds)` directly without repeating the OKLab-to-LMS matrix.
    #[inline(always)]
    pub const fn lms_offsets(&self) -> [f32; 3] {
        [self.dl, self.dm, self.ds]
    }

    /// The colour at OKLab lightness `l`, gamut-clipped toward gray of that lightness.
    #[inline(always)]
    pub fn with_lightness(&self, l: f32) -> [u8; 3] {
        oklab_plan_to_srgb(l, self.dl, self.dm, self.ds)
    }
}

/// Interpolate two straight-alpha RGBA colours in OKLab (alpha linearly) at `t ∈ [0, 1]`.
#[inline]
pub fn lerp_oklab_rgba(c0: [u8; 4], c1: [u8; 4], t: f32) -> [u8; 4] {
    if t <= 0.0 {
        return c0;
    }
    if t >= 1.0 {
        return c1;
    }
    let p = srgb_to_oklab([c0[0], c0[1], c0[2]]);
    let q = srgb_to_oklab([c1[0], c1[1], c1[2]]);
    let [r, g, b] = oklab_to_srgb(std::array::from_fn(|k| p[k] + t * (q[k] - p[k])));
    let a = f32::from(c0[3]) + t * (f32::from(c1[3]) - f32::from(c0[3]));
    [r, g, b, a.round().clamp(0.0, 255.0) as u8]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Correctly rounded `f32` of the exact (double-precision) sRGB decode.
    fn ref_srgb_to_linear(u: u8) -> f32 {
        let c = f64::from(u) / 255.0;
        (if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }) as f32
    }

    fn ref_linear_to_srgb(c: f32) -> u8 {
        let c = c.clamp(0.0, 1.0);
        let s = if c <= 0.0031308 {
            c * 12.92
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        };
        (s * 255.0 + 0.5).clamp(0.0, 255.0) as u8
    }

    #[test]
    fn lightness_plan_matches_oklab_round_trip() {
        for rgb in [[0, 0, 0], [255, 255, 255], [200, 80, 40], [12, 200, 180]] {
            let plan = LightnessPlan::new(rgb);
            let lab = srgb_to_oklab(rgb);
            assert_eq!(plan.lightness(), lab[0]);
            assert_eq!(plan.lms_offsets(), ab_to_lms_offsets(lab[1], lab[2]));
            assert_eq!(plan.with_lightness(lab[0]), oklab_to_srgb(lab));
            for l in [0.0, 0.3, 0.7, 1.0] {
                assert_eq!(plan.with_lightness(l), oklab_to_srgb([l, lab[1], lab[2]]));
            }
        }
    }

    #[test]
    fn srgb_and_cbrt_luts_match_powf_reference() {
        for u in 0..=255u8 {
            assert_eq!(
                srgb_byte_to_linear(u).to_bits(),
                ref_srgb_to_linear(u).to_bits()
            );
        }

        let mut max_lsb_err = 0u8;
        for k in 0..=100_000u32 {
            let c = (k as f32) / 100_000.0;
            let got = linear_to_srgb_ch(c);
            let exp = ref_linear_to_srgb(c);
            max_lsb_err = max_lsb_err.max(got.abs_diff(exp));
        }
        assert_eq!(max_lsb_err, 0, "linear_to_srgb_ch must be 0-LSB exact");

        assert_eq!(fast_cbrt_nonneg_f32(0.0), 0.0);
        assert_eq!(fast_cbrt_nonneg_f32(-1.0), 0.0);
        let mut max_rel = 0.0f32;
        for k in 1..=20_000u32 {
            let x = ((k as f32) / 20_000.0).powi(3);
            let got = fast_cbrt_nonneg_f32(x);
            let exp = x.powf(1.0 / 3.0);
            let rel = (got - exp).abs() / exp.max(1e-30);
            max_rel = max_rel.max(rel);
        }
        assert!(max_rel < 1e-6, "fast_cbrt max rel err {max_rel:e} >= 1e-6");
    }

    #[test]
    fn lerp_oklab_rgba_short_circuits_exact_endpoints() {
        let pairs = [
            ([0, 0, 0, 255], [255, 255, 255, 255]),
            ([12, 34, 56, 128], [210, 99, 17, 255]),
            ([255, 0, 128, 0], [1, 254, 127, 200]),
        ];
        for (c0, c1) in pairs {
            assert_eq!(lerp_oklab_rgba(c0, c1, 0.0), c0);
            assert_eq!(lerp_oklab_rgba(c0, c1, -0.5), c0);
            assert_eq!(lerp_oklab_rgba(c0, c1, 1.0), c1);
            assert_eq!(lerp_oklab_rgba(c0, c1, 1.5), c1);
        }
    }

    #[test]
    fn extreme_finite_chroma_matches_asymptotic_direction_and_nan_falls_back_to_gray() {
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
        for l in [0.5_f32, 0.6_f32] {
            for &(da, db) in &dirs {
                let want = oklab_to_srgb([l, da * 1e4, db * 1e4]);
                for scale in [3.0e38_f32, f32::MAX] {
                    assert_eq!(
                        oklab_to_srgb([l, da * scale, db * scale]),
                        want,
                        "l={l} dir=({da},{db}) scale={scale:e}"
                    );
                }
            }
        }
        // Lightness endpoints still clamp to black/white even at extreme finite chroma.
        assert_eq!(oklab_to_srgb([0.0, 0.0, f32::MAX]), [0, 0, 0]);
        assert_eq!(oklab_to_srgb([1.0, 0.0, f32::MAX]), [255, 255, 255]);

        // Non-finite chroma (NaN or Inf) still falls back to neutral gray at L.
        let gray = oklab_to_srgb([0.5, 0.0, 0.0]);
        assert_eq!(oklab_to_srgb([0.5, f32::NAN, 1e38]), gray);
        assert_eq!(oklab_to_srgb([0.5, 0.0, f32::INFINITY]), gray);
    }
}
