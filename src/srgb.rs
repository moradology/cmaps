//! Shared sRGB transfer-function table (internal).

use std::sync::OnceLock;

/// sRGB byte -> linear value, in double precision: the sRGB companding of `i / 255`, computed
/// once for each of the 256 bytes (2 KiB, lazily initialized once).
///
/// This is the single source of truth for the decode direction: the `f32` OKLab path narrows
/// entries on read, and `ColorFormula` uses it (and its byte-edge thresholds) as is.
#[inline(always)]
pub(crate) fn srgb_to_linear_f64() -> &'static [f64; 256] {
    static LUT: OnceLock<[f64; 256]> = OnceLock::new();
    LUT.get_or_init(|| {
        let mut t = [0.0f64; 256];
        for (i, slot) in t.iter_mut().enumerate() {
            let u = i as f64 / 255.0;
            *slot = if u <= 0.04045 {
                u / 12.92
            } else {
                ((u + 0.055) / 1.055).powf(2.4)
            };
        }
        t
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_the_exact_srgb_decode_and_shared_by_consumers() {
        let t = srgb_to_linear_f64();
        assert_eq!(t[0], 0.0);
        assert_eq!(t[255], 1.0);
        assert!(t.windows(2).all(|w| w[0] < w[1]), "strictly increasing");
        // Linear toe and power segment boundaries.
        assert_eq!(t[10], (10.0 / 255.0) / 12.92);
        assert!(
            (t[128] - 0.215_860_500_113_899_26).abs() < 1e-12,
            "{}",
            t[128]
        );
        // One table: every call hands back the same allocation.
        assert!(std::ptr::eq(t, srgb_to_linear_f64()));
        // The OKLab path reads the same table (narrowed).
        let [l, _, _] = crate::oklab::srgb_to_oklab([255, 255, 255]);
        assert!((l - 1.0).abs() < 1e-5, "{l}");
    }
}
