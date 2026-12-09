//! The 256-entry colormap lookup table shared by named and custom colormaps.

#[cfg(feature = "json")]
use crate::error::ParseColormapError;

/// L1-resident 256-entry colormap LUT in both RGBA8 (`[u32; 256]`) and opaque RGB8 (`[[u8; 3]; 256]`).
#[derive(Clone)]
#[repr(align(64))]
pub struct ColormapLut {
    /// Little-endian packed RGBA8 per entry (`u32::from_le_bytes([r, g, b, a])`).
    pub rgba_u32: [u32; 256],
    /// RGB8 per entry, matching the first three bytes of `rgba_u32`.
    pub rgb: [[u8; 3]; 256],
    /// The palette of a palette PNG with empty pixels: index 0 is transparent and the 256
    /// entries share the other 255. Entry `nodata_merged` shares the index of the entry before
    /// it, the one nearest it in colour, so the picture is exact for the colour maps that
    /// repeat a colour next to itself and, for the rest, one entry is drawn with its
    /// neighbour's colour (one step of one channel for most maps). `nodata_index` places a
    /// byte value.
    pub(crate) nodata_plte: [u8; 768],
    pub(crate) nodata_merged: u8,
}

impl std::fmt::Debug for ColormapLut {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ColormapLut")
            .field("entries", &256usize)
            .field("nodata_merged", &self.nodata_merged)
            .finish_non_exhaustive()
    }
}

/// Where a byte value (rio-tiler's `rescale_u8`) goes in `ColormapLut::nodata_plte`: as
/// arithmetic, not a table, so the loops that call it stay vectorised.
#[inline(always)]
pub fn nodata_index(v: u8, merged: u8) -> u8 {
    v + u8::from(v < merged)
}

impl ColormapLut {
    /// Build a LUT from RGBA and RGB tables (callers must keep both in sync).
    pub fn new(rgba_u32: [u32; 256], rgb: [[u8; 3]; 256]) -> Self {
        let step = |i: usize| -> u32 {
            (0..3)
                .map(|k| u32::from(rgb[i - 1][k].abs_diff(rgb[i][k])).pow(2))
                .sum()
        };
        let nodata_merged = (1..256).min_by_key(|i| step(*i)).unwrap_or(1) as u8;
        let mut nodata_plte = [0u8; 768];
        for v in (0..=255u8).filter(|v| *v != nodata_merged) {
            let at = usize::from(nodata_index(v, nodata_merged)) * 3;
            nodata_plte[at..at + 3].copy_from_slice(&rgb[usize::from(v)]);
        }
        Self {
            rgba_u32,
            rgb,
            nodata_plte,
            nodata_merged,
        }
    }

    /// Build an opaque LUT from a 256-entry RGB table.
    pub fn from_rgb_table(rgb: [[u8; 3]; 256]) -> Self {
        let mut rgba_u32 = [0u32; 256];
        for i in 0..256 {
            let c = rgb[i];
            rgba_u32[i] = u32::from_le_bytes([c[0], c[1], c[2], 255]);
        }
        Self::new(rgba_u32, rgb)
    }

    /// Parse TiTiler custom JSON colormap `{"0":[r,g,b,a], "128":"#rrggbb", ...}`.
    ///
    /// Keys that are not integers in `0..=255` and unparseable colors are skipped.
    ///
    /// Shares the size limits of [`crate::CustomColormap::parse_opt`]
    /// ([`crate::CustomColormap::MAX_JSON_BYTES`] and [`crate::CustomColormap::MAX_ENTRIES`]).
    #[cfg(feature = "json")]
    pub fn from_json_str(json_str: &str) -> Result<Self, ParseColormapError> {
        crate::colormap::check_json_len(json_str)?;
        let val: serde_json::Value = serde_json::from_str(json_str)
            .map_err(|e| ParseColormapError::new(format!("invalid colormap JSON: {e}")))?;
        let obj = val.as_object().ok_or_else(|| {
            ParseColormapError::new(
                "colormap JSON must be an object mapping index -> [r,g,b(,a)] or #rrggbb(aa)",
            )
        })?;
        crate::colormap::check_entry_count(obj.len())?;
        let mut rgba_u32 = [0u32; 256];
        let mut rgb = [[0u8; 3]; 256];
        for (k, v) in obj {
            let Ok(idx) = k.parse::<usize>() else {
                continue;
            };
            if idx >= 256 {
                continue;
            }
            if let Some([r, g, b, a]) = crate::colormap::parse_json_rgba(v) {
                rgb[idx] = [r, g, b];
                rgba_u32[idx] = u32::from_le_bytes([r, g, b, a]);
            }
        }
        Ok(Self::new(rgba_u32, rgb))
    }
}
