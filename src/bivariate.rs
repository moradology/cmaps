//! 2D bivariate colormaps: two rescaled channels `(x, y)` index a pre-baked `256 × 256` RGBA8
//! table (`lut[y * 256 + x]`, 256 KiB), bilinearly interpolated in OKLab between four corner
//! colours once per process.

use std::fmt;
use std::str::FromStr;
use std::sync::OnceLock;

use crate::error::{ColormapError, ColormapErrorKind};
use crate::oklab::{oklab_to_srgb, srgb_to_oklab};

/// A baked `256 × 256` RGBA8 bivariate lookup table, indexed `[y * 256 + x]`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Lut2d {
    rgba: Box<[[u8; 4]]>,
}

impl Lut2d {
    /// Bake a table from four opaque corners `[x0y0, x1y0, x0y1, x1y1]`, bilinear in OKLab.
    pub fn from_corners(corners: [[u8; 3]; 4]) -> Self {
        let lab = corners.map(srgb_to_oklab);
        let mut rgba = vec![[0u8; 4]; 256 * 256].into_boxed_slice();
        for (i, px) in rgba.iter_mut().enumerate() {
            let (tx, ty) = ((i % 256) as f32 / 255.0, (i / 256) as f32 / 255.0);
            let w = [
                (1.0 - tx) * (1.0 - ty),
                tx * (1.0 - ty),
                (1.0 - tx) * ty,
                tx * ty,
            ];
            let mix = std::array::from_fn(|k| (0..4).map(|c| w[c] * lab[c][k]).sum());
            let [r, g, b] = oklab_to_srgb(mix);
            *px = [r, g, b, 255];
        }
        // The OKLab round trip can land a corner 1 LSB off its stop; the corners are the stops.
        for (c, idx) in [0, 255, 255 * 256, 256 * 256 - 1].into_iter().enumerate() {
            let [r, g, b] = corners[c];
            rgba[idx] = [r, g, b, 255];
        }
        Self { rgba }
    }

    /// Entry at byte coordinates `(x, y)`.
    #[inline(always)]
    pub fn at(&self, x: u8, y: u8) -> [u8; 4] {
        self.rgba[usize::from(y) * 256 + usize::from(x)]
    }

    /// Colour for normalized `(x, y) ∈ [0, 1]²` (clamped); transparent when either is non-finite.
    pub fn lookup(&self, x_norm: f32, y_norm: f32) -> [u8; 4] {
        if !(x_norm.is_finite() && y_norm.is_finite()) {
            return [0; 4];
        }
        // Promote to `f64` before scaling: `f32` (24-bit significand) * `255` (8 bits) is
        // exact in `f64` (53 bits), avoiding `f32` double-rounding at half-cell boundaries.
        let byte = |v: f32| (f64::from(v.clamp(0.0, 1.0)) * 255.0).round() as u8;
        self.at(byte(x_norm), byte(y_norm))
    }
}

/// Built-in 2D colormaps.
///
/// Each preset is defined only by its four [`corners`](Self::corners); see `PROVENANCE.md` for
/// their sources.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Colormap2dName {
    /// Grey × red × cyan, from the corner colors of a scheme in Joshua Stevens'
    /// "Bivariate Choropleth Maps: A How-to Guide".
    JoshuaStevens,
    /// Grey × magenta × teal, from the corner colors of Stevens' pink/cyan scheme in the same guide.
    TealMagenta,
    /// Grey × orange (gold) × blue. Original to this crate.
    BlueOrange,
    /// Grey × purple × green. Original to this crate.
    PurpleGreen,
}

impl Colormap2dName {
    /// Every built-in, in listing order.
    pub const ALL: [Self; 4] = [
        Self::JoshuaStevens,
        Self::TealMagenta,
        Self::BlueOrange,
        Self::PurpleGreen,
    ];

    /// Canonical query spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::JoshuaStevens => "joshua_stevens",
            Self::TealMagenta => "teal_magenta",
            Self::BlueOrange => "blue_orange",
            Self::PurpleGreen => "purple_green",
        }
    }

    /// Corner colours `[x0y0, x1y0, x0y1, x1y1]`.
    pub fn corners(self) -> [[u8; 3]; 4] {
        match self {
            Self::JoshuaStevens => [
                [0xe8, 0xe8, 0xe8],
                [0xc8, 0x5a, 0x5a],
                [0x64, 0xac, 0xbe],
                [0x57, 0x42, 0x49],
            ],
            Self::TealMagenta => [
                [0xf3, 0xf3, 0xf3],
                [0xbe, 0x64, 0xac],
                [0x5a, 0xc8, 0xc8],
                [0x3b, 0x49, 0x94],
            ],
            Self::BlueOrange => [
                [0xe8, 0xe8, 0xe8],
                [0xe4, 0xa0, 0x3c],
                [0x4f, 0x8f, 0xc0],
                [0x3c, 0x3c, 0x46],
            ],
            Self::PurpleGreen => [
                [0xf3, 0xf3, 0xf3],
                [0x8c, 0x62, 0xaa],
                [0x4d, 0xaf, 0x4a],
                [0x2a, 0x3a, 0x3a],
            ],
        }
    }

    /// The baked table, built once per process.
    pub fn lut(self) -> &'static Lut2d {
        static LUTS: [OnceLock<Lut2d>; 4] = [const { OnceLock::new() }; 4];
        LUTS[self as usize].get_or_init(|| Lut2d::from_corners(self.corners()))
    }
}

impl AsRef<str> for Colormap2dName {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for Colormap2dName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Colormap2dName {
    type Err = ColormapError;

    /// Case-insensitive; `-` and `_` are interchangeable.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        const MAX_NAME_LEN: usize = 17; // "stevens_pinkgreen"
        let trimmed = s.trim();
        let unknown = || {
            let shown: String = trimmed.chars().take(64).collect();
            ColormapError::new(
                ColormapErrorKind::UnknownName,
                format!(
                    "unknown colormap_2d '{shown}' (expected joshua_stevens, teal_magenta, blue_orange, or purple_green)"
                ),
            )
        };
        if trimmed.len() > MAX_NAME_LEN {
            return Err(unknown());
        }
        let key = trimmed.to_ascii_lowercase().replace('-', "_");
        Ok(match key.as_str() {
            "joshua_stevens" | "joshuastevens" | "stevens" => Self::JoshuaStevens,
            "teal_magenta" | "tealmagenta" | "stevens_pinkgreen" => Self::TealMagenta,
            "blue_orange" | "blueorange" | "stevens_bluegold" => Self::BlueOrange,
            "purple_green" | "purplegreen" => Self::PurpleGreen,
            _ => return Err(unknown()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_name_error_echo_is_bounded() {
        for len in [20, 100, 10_000] {
            let long = "x".repeat(len);
            let msg = long.parse::<Colormap2dName>().unwrap_err().to_string();
            assert!(
                !msg.contains(&"x".repeat(65)),
                "echo not capped at len {len}"
            );
            assert!(msg.len() < 300);
        }
    }

    #[test]
    fn lut_corners_match_stops_and_names_round_trip() {
        for name in Colormap2dName::ALL {
            assert_eq!(name.as_str().parse::<Colormap2dName>().unwrap(), name);
            let lut = name.lut();
            let c = name.corners();
            assert_eq!(lut.at(0, 0), [c[0][0], c[0][1], c[0][2], 255]);
            assert_eq!(lut.at(255, 0), [c[1][0], c[1][1], c[1][2], 255]);
            assert_eq!(lut.at(0, 255), [c[2][0], c[2][1], c[2][2], 255]);
            assert_eq!(lut.at(255, 255), [c[3][0], c[3][1], c[3][2], 255]);
            assert_eq!(lut.lookup(f32::NAN, 0.5), [0; 4]);
            assert_eq!(lut.lookup(0.5, f32::INFINITY), [0; 4]);
        }
        assert!("joshua_tree".parse::<Colormap2dName>().is_err());
        assert!("nope".parse::<Colormap2dName>().is_err());
    }

    #[test]
    fn lookup_matches_exact_f64_rounding_across_all_half_cell_boundaries() {
        let lut = Lut2d::from_corners([[0; 3], [255; 3], [0; 3], [255; 3]]);
        for k in 0..255u16 {
            let exact_mid = (f64::from(k) + 0.5) / 255.0;
            let below = (exact_mid as f32).next_down();
            let mid_f32 = exact_mid as f32;
            let above = (exact_mid as f32).next_up();
            for x in [below, mid_f32, above] {
                let want = (f64::from(x.clamp(0.0, 1.0)) * 255.0).round() as u8;
                assert_eq!(lut.lookup(x, 0.0), lut.at(want, 0), "k={k}, x={x:?}");
            }
        }
    }

    #[test]
    fn colormap2d_from_str_truncates_oversized_error_messages() {
        let prefix = "🌲".repeat(64);
        let msg = format!("{prefix}尾")
            .parse::<Colormap2dName>()
            .unwrap_err()
            .to_string();
        assert!(msg.contains(&prefix) && !msg.contains('尾'));
        let err = "x".repeat(10_000).parse::<Colormap2dName>().unwrap_err();
        assert_eq!(err.kind(), ColormapErrorKind::UnknownName);
        assert!(
            err.to_string().len() < 300,
            "error message should be bounded, got {} bytes",
            err.to_string().len()
        );
    }
}
