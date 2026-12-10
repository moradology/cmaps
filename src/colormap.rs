//! Custom (JSON) colormaps, interpolation spaces, and built-in colormap names.

use crate::error::{ParseColormapError, ParseColormapErrorKind};
use std::collections::HashMap;
#[cfg(feature = "catalog")]
use std::sync::OnceLock;

#[cfg(feature = "json")]
/// Parse a single RGBA channel from JSON: integer or integral float in `0..=255`.
fn parse_json_channel(v: &serde_json::Value) -> Option<u8> {
    if let Some(u) = v.as_u64() {
        return u8::try_from(u).ok();
    }
    let f = v.as_f64()?;
    if f.is_finite() && f.fract() == 0.0 && (0.0..=255.0).contains(&f) {
        Some(f as u8)
    } else {
        None
    }
}

#[cfg(feature = "json")]
/// Parse a TiTiler JSON color value: `[r, g, b]` / `[r, g, b, a]` (integers or integral floats in
/// `0..=255`) or hex `"#rgb"` / `"#rgba"` / `"#rrggbb"` / `"#rrggbbaa"`.
pub(crate) fn parse_json_rgba(v: &serde_json::Value) -> Option<[u8; 4]> {
    if let Some(arr) = v.as_array() {
        if arr.len() == 3 || arr.len() == 4 {
            let r = parse_json_channel(&arr[0])?;
            let g = parse_json_channel(&arr[1])?;
            let b = parse_json_channel(&arr[2])?;
            let a = if arr.len() == 4 {
                parse_json_channel(&arr[3])?
            } else {
                255
            };
            return Some([r, g, b, a]);
        }
    } else if let Some(s) = v.as_str() {
        let trimmed = s.trim();
        let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        match hex.len() {
            3 | 4 => {
                let expand = |i: usize| -> Option<u8> {
                    let nibble = u8::from_str_radix(&hex[i..i + 1], 16).ok()?;
                    Some((nibble << 4) | nibble)
                };
                let r = expand(0)?;
                let g = expand(1)?;
                let b = expand(2)?;
                let a = if hex.len() == 4 { expand(3)? } else { 255 };
                return Some([r, g, b, a]);
            }
            6 | 8 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                let a = if hex.len() == 8 {
                    u8::from_str_radix(&hex[6..8], 16).ok()?
                } else {
                    255
                };
                return Some([r, g, b, a]);
            }
            _ => {}
        }
    }
    None
}

#[cfg(feature = "json")]
fn truncate_key_for_error(k: &str) -> std::borrow::Cow<'_, str> {
    const MAX_CHARS: usize = 64;
    match k.char_indices().nth(MAX_CHARS) {
        Some((idx, _)) => std::borrow::Cow::Owned(format!("{}...", &k[..idx])),
        None => std::borrow::Cow::Borrowed(k),
    }
}

#[cfg(feature = "json")]
pub(crate) fn check_json_len(json_str: &str) -> Result<(), ParseColormapError> {
    if json_str.len() > CustomColormap::MAX_JSON_BYTES {
        return Err(ParseColormapError::with_kind(
            ParseColormapErrorKind::TooLarge,
            format!(
                "colormap JSON is {} bytes (max {})",
                json_str.len(),
                CustomColormap::MAX_JSON_BYTES
            ),
        ));
    }
    Ok(())
}

pub(crate) fn check_entry_count(entries: usize) -> Result<(), ParseColormapError> {
    if entries > CustomColormap::MAX_ENTRIES {
        return Err(ParseColormapError::with_kind(
            ParseColormapErrorKind::TooManyEntries,
            format!(
                "colormap has {entries} entries (max {})",
                CustomColormap::MAX_ENTRIES
            ),
        ));
    }
    Ok(())
}

/// Custom JSON colormap supporting discrete class maps (`{"10": [r,g,b,a], ...}`),
/// linear continuous ramps (`{"0":"#0000ff","255":"#ff0000"}`), and interval colormaps
/// (`[[[min, max], [r,g,b,a]], ...]`).
#[derive(Debug, Clone)]
pub enum CustomColormap {
    /// Exact class lookup: keys `0..=255` live in `lut`, any other integer key in `extra`.
    Discrete {
        /// Colors for keys `0..=255`; unset keys are transparent black.
        lut: Box<ColormapLut>,
        /// Colors for integer keys outside `0..=255`. Entries keyed `0..=255` are shadowed by
        /// `lut` and never read, and no entry is reachable unless `direct_lookup` is true
        /// (a rescaled lookup always lands in `0..=255`). The constructors and parsers keep
        /// this map free of in-range keys.
        extra: HashMap<i64, [u8; 4]>,
        /// When true (no explicit rescale was supplied), look up raw integer values directly
        /// instead of rescaling by the dtype range (preserves classified `Uint16`/`Int16`/`Float32` rasters).
        direct_lookup: bool,
    },
    /// Continuous ramp interpolated between sorted stops.
    ///
    /// Prefer [`CustomColormap::linear_from_stops`] or the JSON parsers, which keep `stops`
    /// sorted. The `oklab` field is only a *mode flag*: `Some(_)` selects OKLab interpolation
    /// and `None` selects sRGB. Its contents are never read — lookups convert the two enclosing
    /// stops from `stops` — so a stale or mismatched cache can never change the result.
    Linear {
        /// Sorted `(stop_value, [r, g, b, a])` control points.
        stops: Vec<(f32, [u8; 4])>,
        /// Look up raw pixel values instead of rescaling them into `0..=255`.
        direct_lookup: bool,
        /// `Some(_)` interpolates in OKLab, `None` lerps in sRGB. Only the variant matters:
        /// [`CustomColormap::with_space`] stores an empty (allocation-free) slice, and any
        /// contents in a hand-built value are ignored. (Phase 2 replaces this with a plain
        /// [`ColormapSpace`].)
        oklab: Option<Box<[[f32; 3]]>>,
    },
    /// Half-open `[min, max)` intervals; when several match, the last one wins.
    Intervals {
        /// `(min, max, color)` entries in JSON order.
        intervals: Vec<(f32, f32, [u8; 4])>,
        /// Look up raw pixel values instead of rescaling them into `0..=255`.
        direct_lookup: bool,
    },
}

impl CustomColormap {
    /// Largest custom colormap JSON text accepted by the string parsers (1 MiB).
    pub const MAX_JSON_BYTES: usize = 1 << 20;

    /// Largest number of entries (classes, stops, or intervals) accepted from JSON.
    ///
    /// Interval lookup scans every interval per pixel, so this bounds per-pixel cost.
    pub const MAX_ENTRIES: usize = 4096;

    /// Build a direct-lookup discrete colormap from an embedded TIFF Tag 320 RGBA palette.
    pub fn from_rgba_palette(entries: &[[u8; 4]]) -> Self {
        let mut rgba_u32 = [0u32; 256];
        let mut rgb = [[0u8; 3]; 256];
        let mut extra = HashMap::new();
        for (idx, &[r, g, b, a]) in entries.iter().enumerate() {
            if idx < 256 {
                rgb[idx] = [r, g, b];
                rgba_u32[idx] = u32::from_le_bytes([r, g, b, a]);
            } else {
                extra.insert(idx as i64, [r, g, b, a]);
            }
        }
        Self::Discrete {
            lut: Box::new(ColormapLut::new(rgba_u32, rgb)),
            extra,
            direct_lookup: true,
        }
    }

    #[cfg(feature = "json")]
    /// Parse a TiTiler custom JSON colormap (object for discrete classes, array for intervals),
    /// returning `Err` on empty `{}` / `[]`. Use [`Self::parse_opt`] for TiTiler HTTP parity
    /// where empty `{}` / `[]` means "no colormap".
    pub fn from_json_str(
        json_str: &str,
        rescale_explicit: bool,
    ) -> Result<Self, ParseColormapError> {
        Self::from_json_str_with_type(json_str, rescale_explicit, false)
    }

    #[cfg(feature = "json")]
    /// Parse a TiTiler custom JSON colormap with optional `colormap_type=linear` interpolation,
    /// returning `Err` on empty `{}` / `[]`. Use [`Self::parse_opt`] for TiTiler HTTP parity
    /// where empty `{}` / `[]` means "no colormap".
    pub fn from_json_str_with_type(
        json_str: &str,
        rescale_explicit: bool,
        linear: bool,
    ) -> Result<Self, ParseColormapError> {
        Self::parse_opt(json_str, rescale_explicit, linear)?
            .ok_or_else(|| ParseColormapError::new("colormap JSON must contain at least one entry"))
    }

    #[cfg(feature = "json")]
    /// Parse a TiTiler custom JSON colormap with optional `colormap_type=linear` interpolation.
    ///
    /// Empty JSON objects (`{}`) and arrays (`[]`) return `Ok(None)`, matching TiTiler /
    /// `rio-tiler` where an empty colormap means "no colormap". Malformed JSON or invalid
    /// keys/colors/bounds return `Err`.
    ///
    /// Input longer than [`Self::MAX_JSON_BYTES`] is rejected with
    /// [`ParseColormapErrorKind::TooLarge`] before any parsing, and colormaps with more than
    /// [`Self::MAX_ENTRIES`] entries with [`ParseColormapErrorKind::TooManyEntries`].
    pub fn parse_opt(
        json_str: &str,
        rescale_explicit: bool,
        linear: bool,
    ) -> Result<Option<Self>, ParseColormapError> {
        check_json_len(json_str)?;
        let val: serde_json::Value = serde_json::from_str(json_str)
            .map_err(|e| ParseColormapError::new(format!("invalid colormap JSON: {e}")))?;
        Self::from_json_value(&val, rescale_explicit, linear)
    }

    #[cfg(feature = "json")]
    /// Build a custom colormap from decoded JSON, treating empty maps as absent.
    ///
    /// Colormaps with more than [`Self::MAX_ENTRIES`] entries are rejected with
    /// [`ParseColormapErrorKind::TooManyEntries`].
    pub fn from_json_value(
        val: &serde_json::Value,
        rescale_explicit: bool,
        linear: bool,
    ) -> Result<Option<Self>, ParseColormapError> {
        let entries = match val {
            serde_json::Value::Object(obj) => obj.len(),
            serde_json::Value::Array(arr) => arr.len(),
            _ => 0,
        };
        check_entry_count(entries)?;
        Self::from_json_value_inner(val, rescale_explicit, linear).map_err(ParseColormapError::new)
    }

    /// Build a linear ramp from `(stop_value, [r, g, b, a])` control points, interpolated in
    /// `space`.
    ///
    /// Stops are sorted and de-duplicated (first wins), and the colour space is applied here, so
    /// the result is always internally consistent. Prefer this over constructing
    /// [`CustomColormap::Linear`] by hand. Returns an error for an empty stop list, more than
    /// [`Self::MAX_ENTRIES`] stops, or a non-finite stop value.
    pub fn linear_from_stops(
        mut stops: Vec<(f32, [u8; 4])>,
        direct_lookup: bool,
        space: ColormapSpace,
    ) -> Result<Self, ParseColormapError> {
        if stops.is_empty() {
            return Err(ParseColormapError::new(
                "linear colormap must contain at least one stop",
            ));
        }
        check_entry_count(stops.len())?;
        if let Some(&(bad, _)) = stops.iter().find(|(k, _)| !k.is_finite()) {
            return Err(ParseColormapError::new(format!(
                "invalid linear colormap stop {bad}: expected a finite number"
            )));
        }
        stops.sort_by(|a, b| a.0.total_cmp(&b.0));
        stops.dedup_by(|a, b| a.0 == b.0);
        Ok(Self::Linear {
            stops,
            direct_lookup,
            oklab: None,
        }
        .with_space(space))
    }

    #[cfg(feature = "json")]
    fn from_json_value_inner(
        val: &serde_json::Value,
        rescale_explicit: bool,
        linear: bool,
    ) -> Result<Option<Self>, String> {
        if let Some(obj) = val.as_object() {
            if obj.is_empty() {
                return Ok(None);
            }
            if linear {
                let mut stops: Vec<(f32, [u8; 4])> = Vec::with_capacity(obj.len());
                for (k, v) in obj {
                    let key = k.trim().parse::<f32>().map_err(|_| {
                        format!(
                            "invalid linear colormap stop key '{}': expected a finite number",
                            truncate_key_for_error(k)
                        )
                    })?;
                    if !key.is_finite() {
                        return Err(format!(
                            "invalid linear colormap stop key '{}': expected a finite number",
                            truncate_key_for_error(k)
                        ));
                    }
                    let rgba = parse_json_rgba(v).ok_or_else(|| {
                        format!(
                            "invalid color for colormap stop '{}': expected [r,g,b(,a)] or #rgb(a)/#rrggbb(aa)",
                            truncate_key_for_error(k)
                        )
                    })?;
                    stops.push((key, rgba));
                }
                stops.sort_by(|a, b| a.0.total_cmp(&b.0));
                stops.dedup_by(|a, b| a.0 == b.0);
                return Ok(Some(Self::Linear {
                    stops,
                    direct_lookup: !rescale_explicit,
                    oklab: None,
                }));
            }
            let mut rgba_u32 = [0u32; 256];
            let mut rgb = [[0u8; 3]; 256];
            let mut extra = HashMap::new();
            for (k, v) in obj {
                let key = k.trim().parse::<i64>().map_err(|_| {
                    format!(
                        "invalid discrete colormap key '{}': expected an integer",
                        truncate_key_for_error(k)
                    )
                })?;
                let [r, g, b, a] = parse_json_rgba(v).ok_or_else(|| {
                    format!(
                        "invalid color for colormap key '{}': expected [r,g,b(,a)] or #rgb(a)/#rrggbb(aa)",
                        truncate_key_for_error(k)
                    )
                })?;
                if (0..=255).contains(&key) {
                    let idx = key as usize;
                    rgb[idx] = [r, g, b];
                    rgba_u32[idx] = u32::from_le_bytes([r, g, b, a]);
                } else {
                    extra.insert(key, [r, g, b, a]);
                }
            }
            Ok(Some(Self::Discrete {
                lut: Box::new(ColormapLut::new(rgba_u32, rgb)),
                extra,
                direct_lookup: !rescale_explicit,
            }))
        } else if let Some(arr) = val.as_array() {
            if arr.is_empty() {
                return Ok(None);
            }
            let mut intervals = Vec::with_capacity(arr.len());
            for item in arr {
                let pair = item.as_array().ok_or_else(|| {
                    "interval colormap entries must be [[min, max], color]".to_string()
                })?;
                if pair.len() != 2 {
                    return Err("interval colormap entries must be [[min, max], color]".to_string());
                }
                let bounds = pair[0]
                    .as_array()
                    .ok_or_else(|| "interval colormap bounds must be [min, max]".to_string())?;
                if bounds.len() != 2 {
                    return Err("interval colormap bounds must be [min, max]".to_string());
                }
                // Preserve ±inf when finite f64 sentinel bounds (e.g. -1e308 / 1.7976931348623157e308)
                // overflow f32, so open-ended interval comparisons (`x >= lo && x < hi`) keep working.
                let lo = bounds[0]
                    .as_f64()
                    .ok_or_else(|| "interval min must be a number".to_string())?
                    as f32;
                let hi = bounds[1]
                    .as_f64()
                    .ok_or_else(|| "interval max must be a number".to_string())?
                    as f32;
                if lo.is_nan() || hi.is_nan() {
                    return Err("interval bounds must not be NaN".to_string());
                }
                let color = parse_json_rgba(&pair[1]).ok_or_else(|| {
                    "interval color must be [r,g,b(,a)] or #rgb(a)/#rrggbb(aa)".to_string()
                })?;
                intervals.push((lo, hi, color));
            }
            Ok(Some(Self::Intervals {
                intervals,
                direct_lookup: !rescale_explicit,
            }))
        } else {
            Err(
                "colormap JSON must be an object {idx: color} or interval array [[[min,max], color], ...]"
                    .to_string(),
            )
        }
    }

    /// Interpolate a linear ramp in `space`. For [`ColormapSpace::Oklab`] the two stops enclosing
    /// each pixel are converted to OKLab at lookup time (a LUT plus a cheap cube root; nothing
    /// is precomputed); [`ColormapSpace::Srgb`] clears the OKLab mode. Non-linear colormaps are
    /// returned unchanged.
    pub fn with_space(self, space: ColormapSpace) -> Self {
        match self {
            Self::Linear {
                stops,
                direct_lookup,
                ..
            } => {
                // A single stop never interpolates, so it stays on the sRGB path.
                let oklab = (space == ColormapSpace::Oklab && stops.len() >= 2)
                    .then(|| Vec::new().into_boxed_slice());
                Self::Linear {
                    stops,
                    direct_lookup,
                    oklab,
                }
            }
            other => other,
        }
    }

    /// True when this colormap indexes raw (unrescaled) pixel values directly.
    #[inline(always)]
    pub fn uses_direct_lookup(&self) -> bool {
        match self {
            Self::Discrete { direct_lookup, .. }
            | Self::Linear { direct_lookup, .. }
            | Self::Intervals { direct_lookup, .. } => *direct_lookup,
        }
    }

    /// Map a finite pixel using a supplied reciprocal scale (`255 / span`).
    /// When [`Self::uses_direct_lookup`] is true the raw value is used and the rescale
    /// arguments are ignored.
    /// With explicit range endpoints, [`Self::lookup_range`] retains their full precision.
    #[inline(always)]
    pub fn lookup(&self, v: f32, rescale_min: f32, inv_range: f32) -> [u8; 4] {
        self.lookup_scaled(v, || {
            // Callers with only a rounded reciprocal can still recognize the upper endpoint
            // by applying the same rounding to the candidate span.
            if v != rescale_min && 255.0 / (v - rescale_min) == inv_range {
                255.0
            } else {
                (f64::from(v) - f64::from(rescale_min)) * f64::from(inv_range)
            }
        })
    }

    /// Map a finite pixel using the original endpoints of its rescale interval.
    pub fn lookup_range(&self, v: f32, min: f32, max: f32) -> [u8; 4] {
        self.lookup_scaled(v, || {
            if min == max {
                return 0.0;
            }
            (f64::from(v) - f64::from(min)) / (f64::from(max) - f64::from(min)) * 255.0
        })
    }

    fn lookup_scaled(&self, v: f32, scaled: impl FnOnce() -> f64) -> [u8; 4] {
        let direct = self.uses_direct_lookup();
        let x = if direct {
            f64::from(v)
        } else {
            scaled().clamp(0.0, 255.0)
        };
        match self {
            Self::Discrete { lut, extra, .. } => {
                if direct && (x.fract() != 0.0 || x < i64::MIN as f64 || x >= -(i64::MIN as f64)) {
                    return [0; 4];
                }
                let key = x as i64;
                if (0..=255).contains(&key) {
                    lut.rgba_u32[key as usize].to_le_bytes()
                } else {
                    extra.get(&key).copied().unwrap_or([0; 4])
                }
            }
            Self::Linear { stops, oklab, .. } => {
                // Interpolate in f64: differences of finite f32 stops (e.g. -3e38..3e38)
                // overflow f32 to infinity, which would collapse the weight to 0.
                if stops.is_empty() {
                    return [0, 0, 0, 0];
                }
                if x <= f64::from(stops[0].0) {
                    return stops[0].1;
                }
                let last = stops.len() - 1;
                if x >= f64::from(stops[last].0) {
                    return stops[last].1;
                }
                let hi_idx = stops.partition_point(|&(k, _)| f64::from(k) < x);
                if hi_idx == 0 {
                    return stops[0].1;
                }
                let (k0, c0) = stops[hi_idx - 1];
                let (k1, c1) = stops[hi_idx];
                let (k0, k1) = (f64::from(k0), f64::from(k1));
                let span = k1 - k0;
                // Also catches NaN stops in hand-built (unsorted) ramps.
                if span.is_nan() || span <= 0.0 {
                    return c1;
                }
                let t = ((x - k0) / span).clamp(0.0, 1.0) as f32;
                if oklab.is_some() {
                    // The endpoints always come from `stops`; `oklab` only selects the mode, so
                    // it cannot go stale.
                    let (p, q) = (
                        crate::oklab::srgb_to_oklab([c0[0], c0[1], c0[2]]),
                        crate::oklab::srgb_to_oklab([c1[0], c1[1], c1[2]]),
                    );
                    let [r, g, b] = crate::oklab::oklab_to_srgb(std::array::from_fn(|k| {
                        p[k] + t * (q[k] - p[k])
                    }));
                    let a = (f32::from(c0[3]) + t * (f32::from(c1[3]) - f32::from(c0[3])))
                        .round()
                        .clamp(0.0, 255.0) as u8;
                    return [r, g, b, a];
                }
                let lerp = |a: u8, b: u8| -> u8 {
                    (a as f32 + t * (b as f32 - a as f32))
                        .round()
                        .clamp(0.0, 255.0) as u8
                };
                [
                    lerp(c0[0], c1[0]),
                    lerp(c0[1], c1[1]),
                    lerp(c0[2], c1[2]),
                    lerp(c0[3], c1[3]),
                ]
            }
            Self::Intervals { intervals, .. } => {
                for &(lo, hi, rgba) in intervals.iter().rev() {
                    if x >= f64::from(lo) && x < f64::from(hi) {
                        return rgba;
                    }
                }
                [0, 0, 0, 0]
            }
        }
    }
}

/// Colour space in which `colormap_type=linear` ramps (and 2D colormaps) are interpolated.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ColormapSpace {
    /// Per-channel sRGB lerp (TiTiler default).
    #[default]
    Srgb,
    /// Perceptual OKLab interpolation with gamut clipping.
    Oklab,
}

impl std::fmt::Display for ColormapSpace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Srgb => "srgb",
            Self::Oklab => "oklab",
        })
    }
}

impl std::str::FromStr for ColormapSpace {
    type Err = ParseColormapError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "srgb" => Ok(Self::Srgb),
            "oklab" => Ok(Self::Oklab),
            other => Err(ParseColormapError::new(format!(
                "unknown colormap_space '{other}' (expected srgb or oklab)"
            ))),
        }
    }
}

pub use crate::lut::ColormapLut;
use crate::lut::nodata_index;

impl ColormapLut {
    /// Closest-color-neighbor 256-entry RGB palette for indexed PNGs with transparent nodata
    /// at index 0, and the colormap entry (`1..=255`) merged into its predecessor.
    #[inline]
    pub fn nodata_plte(&self) -> (&[u8; 768], u8) {
        (&self.nodata_plte, self.nodata_merged)
    }
}

/// Build the closest-color-neighbor nodata PNG palette (`[u8; 768]`) and merged entry index
/// directly from a 256-entry RGB table, matching [`ColormapLut::nodata_plte`] bit-for-bit.
pub fn build_nodata_plte(rgb: &[[u8; 3]; 256]) -> ([u8; 768], u8) {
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
    (nodata_plte, nodata_merged)
}

#[cfg(feature = "catalog")]
const fn identity_grayscale_rgb() -> [[u8; 3]; 256] {
    let mut table = [[0u8; 3]; 256];
    let mut i = 0usize;
    while i < 256 {
        let v = i as u8;
        table[i] = [v, v, v];
        i += 1;
    }
    table
}

#[cfg(feature = "catalog")]
/// Spellings not present in `rio-tiler`'s 211-entry catalog that alias an existing catalog ramp.
const ALIASES: &[(&str, &str)] = &[("grey", "gray"), ("ndvi", "rdylgn")];

#[cfg(feature = "catalog")]
/// A built-in colormap: one of the 211 `rio-tiler` catalog entries or the identity grayscale ramp.
///
/// Parse with [`str::parse`] / [`ColormapName::from_str_opt`] (case-insensitive, with the
/// aliases `grey` and `ndvi`; `grayscale` is [`ColormapName::Grayscale`] itself), then call
/// [`ColormapName::lut`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColormapName {
    /// Identity 0..=255 grayscale ramp used when a single-band raster is drawn without a
    /// colormap (distinct from matplotlib's `gray` in the catalog, which rounds 24 entries by 1).
    Grayscale,
    /// Index into the full 211-entry `rio-tiler` colormap catalog (`COLORMAP_CATALOG_NAMES`).
    Catalog(u16),
}

#[cfg(feature = "catalog")]
impl ColormapName {
    /// Named catalog constants so internal defaults and explicit colormap lookups
    /// resolve to the exact same `Catalog(idx)` entry and LUT bytes.
    /// The `viridis` catalog colormap.
    #[allow(non_upper_case_globals)]
    pub const Viridis: Self = Self::Catalog(crate::colormap_catalog::lookup_catalog_index_const(
        "viridis",
    ));
    /// The `magma` catalog colormap.
    #[allow(non_upper_case_globals)]
    pub const Magma: Self =
        Self::Catalog(crate::colormap_catalog::lookup_catalog_index_const("magma"));
    /// The `plasma` catalog colormap.
    #[allow(non_upper_case_globals)]
    pub const Plasma: Self = Self::Catalog(crate::colormap_catalog::lookup_catalog_index_const(
        "plasma",
    ));
    /// The `inferno` catalog colormap.
    #[allow(non_upper_case_globals)]
    pub const Inferno: Self = Self::Catalog(crate::colormap_catalog::lookup_catalog_index_const(
        "inferno",
    ));
    /// The `turbo` catalog colormap.
    #[allow(non_upper_case_globals)]
    pub const Turbo: Self =
        Self::Catalog(crate::colormap_catalog::lookup_catalog_index_const("turbo"));
    /// The `terrain` catalog colormap.
    #[allow(non_upper_case_globals)]
    pub const Terrain: Self = Self::Catalog(crate::colormap_catalog::lookup_catalog_index_const(
        "terrain",
    ));
    /// The `coolwarm` catalog colormap.
    #[allow(non_upper_case_globals)]
    pub const Coolwarm: Self = Self::Catalog(crate::colormap_catalog::lookup_catalog_index_const(
        "coolwarm",
    ));
    /// The `rdylgn (alias `ndvi`)` catalog colormap.
    #[allow(non_upper_case_globals)]
    pub const Ndvi: Self = Self::Catalog(crate::colormap_catalog::lookup_catalog_index_const(
        "rdylgn",
    ));

    /// Validated constructor for [`ColormapName::Catalog`]: `None` when `idx` is not a catalog
    /// index (`idx >= COLORMAP_CATALOG_NAMES.len()`).
    pub fn from_index(idx: u16) -> Option<Self> {
        (usize::from(idx) < crate::colormap_catalog::COLORMAP_CATALOG_NAMES.len())
            .then_some(Self::Catalog(idx))
    }

    /// False only for a hand-built [`ColormapName::Catalog`] whose index is out of range.
    pub fn is_valid(self) -> bool {
        match self {
            Self::Grayscale => true,
            Self::Catalog(idx) => Self::from_index(idx).is_some(),
        }
    }

    /// The name with an out-of-range catalog index resolved to the last catalog entry.
    ///
    /// The one place that decides what an invalid [`ColormapName::Catalog`] means, so
    /// [`Self::as_str`], [`Self::lut`] and `Display` always describe the same colormap.
    fn resolved(self) -> Self {
        match self {
            Self::Catalog(idx) => {
                let last = crate::colormap_catalog::COLORMAP_CATALOG_NAMES.len() - 1;
                Self::Catalog(idx.min(last as u16))
            }
            other => other,
        }
    }

    /// Canonical lowercase name (`"grayscale"` for [`ColormapName::Grayscale`]).
    ///
    /// An out-of-range [`ColormapName::Catalog`] index resolves to the last catalog entry, the
    /// same colormap [`Self::lut`] returns; use [`Self::try_as_str`] to detect it.
    pub fn as_str(self) -> &'static str {
        match self.resolved() {
            Self::Grayscale => "grayscale",
            Self::Catalog(idx) => crate::colormap_catalog::COLORMAP_CATALOG_NAMES[usize::from(idx)],
        }
    }

    /// Like [`Self::as_str`], but `None` for an out-of-range catalog index.
    pub fn try_as_str(self) -> Option<&'static str> {
        self.is_valid().then(|| self.as_str())
    }

    /// Like [`Self::lut`], but `None` for an out-of-range catalog index.
    pub fn try_lut(self) -> Option<&'static ColormapLut> {
        self.is_valid().then(|| self.lut())
    }

    /// Case-insensitive lookup by catalog name or alias, `None` when unknown. Unlike
    /// [`str::parse`], this does not trim whitespace.
    pub fn from_str_opt(s: &str) -> Option<Self> {
        let lower = s.to_ascii_lowercase();
        // Must mirror `as_str` so that `Display` -> `FromStr` round-trips.
        if lower == "grayscale" {
            return Some(Self::Grayscale);
        }
        let canonical = ALIASES
            .iter()
            .find_map(|&(alias, target)| (alias == lower).then_some(target))
            .unwrap_or(lower.as_str());
        crate::colormap_catalog::lookup_catalog_index(canonical).map(Self::Catalog)
    }

    /// The static 256-entry LUT for this colormap (built once, never reallocated).
    ///
    /// An out-of-range [`ColormapName::Catalog`] index resolves to the last catalog entry, the
    /// same colormap [`Self::as_str`] names; use [`Self::try_lut`] to detect it.
    pub fn lut(self) -> &'static ColormapLut {
        match self.resolved() {
            Self::Catalog(idx) => crate::colormap_catalog::catalog_lut(idx),
            Self::Grayscale => {
                static LUT: OnceLock<ColormapLut> = OnceLock::new();
                LUT.get_or_init(|| ColormapLut::from_rgb_table(identity_grayscale_rgb()))
            }
        }
    }
}

#[cfg(feature = "catalog")]
impl std::fmt::Display for ColormapName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(feature = "catalog")]
impl std::str::FromStr for ColormapName {
    type Err = ParseColormapError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let trimmed = s.trim();
        Self::from_str_opt(trimmed).ok_or_else(|| {
            ParseColormapError::new(format!(
                "unknown colormap '{trimmed}' (expected a rio-tiler colormap name such as viridis, magma, plasma, inferno, turbo, terrain, coolwarm, rdylgn)"
            ))
        })
    }
}

#[cfg(all(test, feature = "json", feature = "catalog"))]
mod tests;
