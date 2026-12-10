//! Custom colormaps (discrete, linear, interval), interpolation spaces, and rescaling.

use crate::error::{ColormapError, ColormapErrorKind};
use crate::lut::ColormapLut;
use std::collections::HashMap;

#[cfg(feature = "json")]
mod json;

/// A user-supplied colormap: discrete classes, a linear ramp, or half-open intervals.
///
/// A colormap is a pure function from a key to a colour ([`Self::color_at`]). Whether the key
/// is a raw pixel value or a value rescaled into `0..=255` is the caller's choice; use
/// [`Rescale`] for the latter. The representation is private, so every value is valid: stops
/// are finite, sorted and unique, interval bounds are not NaN, and discrete keys `0..=255` live
/// only in the dense table.
///
/// ```
/// use cmaps::{ColormapSpace, CustomColormap, Rescale};
///
/// let ramp = CustomColormap::linear(
///     [(0.0, [0, 0, 255, 255]), (1000.0, [255, 0, 0, 255])],
///     ColormapSpace::Srgb,
/// )?;
/// assert_eq!(ramp.color_at(0.0), [0, 0, 255, 255]);
/// assert_eq!(ramp.color_at(500.0), [128, 0, 128, 255]);
///
/// // Rescaled lookup: the caller maps values into 0..=255 first.
/// let classes = CustomColormap::discrete([(0, [0, 0, 0, 255]), (255, [255, 255, 255, 255])])?;
/// let rescale = Rescale::new(0.0, 4000.0);
/// assert_eq!(classes.color_at(f64::from(rescale.to_index(4000.0))), [255; 4]);
/// # Ok::<(), cmaps::ColormapError>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct CustomColormap {
    repr: Repr,
}

#[derive(Debug, Clone, PartialEq)]
enum Repr {
    /// Exact class lookup: keys `0..=255` in `dense`, every other key in `sparse`.
    Discrete {
        dense: Box<ColormapLut>,
        sparse: HashMap<i64, [u8; 4]>,
    },
    /// Ramp between finite, strictly increasing stops.
    Linear {
        stops: Vec<(f64, [u8; 4])>,
        interp: Interp,
    },
    /// Half-open `[min, max)` spans in input order; the last match wins.
    Intervals(Vec<(f64, f64, [u8; 4])>),
}

/// How a linear ramp blends between stops.
#[derive(Debug, Clone, PartialEq)]
enum Interp {
    /// Per-channel lerp in sRGB.
    Srgb,
    /// OKLab lerp; entry `i` is stop `i`'s colour in OKLab (built with the stops, so it
    /// always has their length).
    Oklab(Box<[[f32; 3]]>),
}

/// Read-only view of a [`CustomColormap`]'s representation, for callers that specialise on
/// the kind of map (for example uploading a discrete map's table to a GPU).
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub enum ColormapView<'a> {
    /// Exact class lookup.
    Discrete {
        /// Colours for keys `0..=255`; unset keys are transparent black.
        dense: &'a ColormapLut,
        /// Colours for integer keys outside `0..=255` (never keys inside that range).
        sparse: &'a HashMap<i64, [u8; 4]>,
    },
    /// Continuous ramp.
    Linear {
        /// Finite, strictly increasing `(key, rgba)` stops (at least one).
        stops: &'a [(f64, [u8; 4])],
        /// The space colours are blended in.
        space: ColormapSpace,
    },
    /// Half-open `[min, max)` spans in input order; when several match, the last one wins.
    Intervals(&'a [(f64, f64, [u8; 4])]),
}

/// Collect at most `CustomColormap::MAX_ENTRIES` items, failing fast past the cap and on
/// empty input.
fn collect_capped<T>(
    items: impl IntoIterator<Item = T>,
    what: &str,
) -> Result<Vec<T>, ColormapError> {
    let mut out = Vec::new();
    for item in items {
        if out.len() == CustomColormap::MAX_ENTRIES {
            return Err(ColormapError::new(
                ColormapErrorKind::TooManyEntries,
                format!(
                    "{what} has more than {} entries",
                    CustomColormap::MAX_ENTRIES
                ),
            ));
        }
        out.push(item);
    }
    if out.is_empty() {
        return Err(ColormapError::new(
            ColormapErrorKind::Empty,
            format!("{what} must contain at least one entry"),
        ));
    }
    Ok(out)
}

impl CustomColormap {
    /// Largest number of entries (classes, stops, or intervals) a colormap may have.
    ///
    /// Interval lookup scans every interval per pixel, so this bounds per-pixel cost.
    pub const MAX_ENTRIES: usize = 4096;

    /// Exact class map from `(key, rgba)` entries. When a key repeats, the last entry wins;
    /// keys not listed map to transparent black.
    ///
    /// Errors: [`ColormapErrorKind::Empty`] for no entries, [`ColormapErrorKind::TooManyEntries`]
    /// for more than [`Self::MAX_ENTRIES`].
    pub fn discrete(
        entries: impl IntoIterator<Item = (i64, [u8; 4])>,
    ) -> Result<Self, ColormapError> {
        let entries = collect_capped(entries, "discrete colormap")?;
        Ok(Self::discrete_unchecked(entries))
    }

    /// Discrete map from any number of entries (callers enforce their own limits).
    fn discrete_unchecked(entries: impl IntoIterator<Item = (i64, [u8; 4])>) -> Self {
        let mut dense = [[0u8; 4]; 256];
        let mut sparse = HashMap::new();
        for (key, rgba) in entries {
            match u8::try_from(key) {
                Ok(byte) => dense[usize::from(byte)] = rgba,
                Err(_) => {
                    sparse.insert(key, rgba);
                }
            }
        }
        Self {
            repr: Repr::Discrete {
                dense: Box::new(ColormapLut::from_rgba(&dense)),
                sparse,
            },
        }
    }

    /// Linear ramp through `(key, rgba)` stops, blended in `space`. Stops are sorted; when a
    /// key repeats, the first stop wins. Keys below the first stop take its colour, keys above
    /// the last take the last one's.
    ///
    /// Errors: [`ColormapErrorKind::Empty`] for no stops, [`ColormapErrorKind::TooManyEntries`]
    /// for more than [`Self::MAX_ENTRIES`] (counted before de-duplication), and
    /// [`ColormapErrorKind::InvalidEntry`] for a non-finite key.
    pub fn linear(
        stops: impl IntoIterator<Item = (f64, [u8; 4])>,
        space: ColormapSpace,
    ) -> Result<Self, ColormapError> {
        let mut stops = collect_capped(stops, "linear colormap")?;
        if let Some(&(bad, _)) = stops.iter().find(|(k, _)| !k.is_finite()) {
            return Err(ColormapError::new(
                ColormapErrorKind::InvalidEntry,
                format!("invalid linear colormap stop {bad}: expected a finite number"),
            ));
        }
        // `total_cmp` orders -0.0 before +0.0; canonicalise so equal keys keep input order.
        for (k, _) in &mut stops {
            *k += 0.0;
        }
        stops.sort_by(|a, b| a.0.total_cmp(&b.0));
        stops.dedup_by(|later, earlier| later.0 == earlier.0);
        let interp = match space {
            ColormapSpace::Srgb => Interp::Srgb,
            ColormapSpace::Oklab => Interp::Oklab(
                stops
                    .iter()
                    .map(|&(_, [r, g, b, _])| crate::oklab::srgb_to_oklab([r, g, b]))
                    .collect(),
            ),
        };
        Ok(Self {
            repr: Repr::Linear { stops, interp },
        })
    }

    /// Interval map from `(min, max, rgba)` half-open spans `[min, max)`. Bounds may be
    /// infinite for open-ended spans; when several spans contain a key, the last one wins, and
    /// keys in no span map to transparent black.
    ///
    /// Errors: [`ColormapErrorKind::Empty`] for no spans, [`ColormapErrorKind::TooManyEntries`]
    /// for more than [`Self::MAX_ENTRIES`], and [`ColormapErrorKind::InvalidEntry`] for a NaN
    /// bound.
    pub fn intervals(
        spans: impl IntoIterator<Item = (f64, f64, [u8; 4])>,
    ) -> Result<Self, ColormapError> {
        let spans = collect_capped(spans, "interval colormap")?;
        if spans.iter().any(|(lo, hi, _)| lo.is_nan() || hi.is_nan()) {
            return Err(ColormapError::new(
                ColormapErrorKind::InvalidEntry,
                "interval bounds must not be NaN",
            ));
        }
        Ok(Self {
            repr: Repr::Intervals(spans),
        })
    }

    /// Discrete map from a palette (for example a TIFF ColorMap tag): entry `i` is key `i`.
    /// Unlike [`Self::discrete`] this accepts any length, including more than
    /// [`Self::MAX_ENTRIES`] entries (a 16-bit palette has 65536) and none at all.
    pub fn from_rgba_palette(entries: &[[u8; 4]]) -> Self {
        Self::discrete_unchecked((0i64..).zip(entries.iter().copied()))
    }

    /// The colour for `key`.
    ///
    /// * Discrete: exact match on an integral key; fractional and NaN keys, and keys without
    ///   a class, are transparent black. For a rescaled lookup pass the truncated byte,
    ///   `f64::from(rescale.to_index(v))`, as rio-tiler does.
    /// * Linear: blended between the enclosing stops, clamped to the end colours.
    /// * Intervals: the last span with `min <= key < max`, else transparent black.
    #[inline]
    pub fn color_at(&self, key: f64) -> [u8; 4] {
        match &self.repr {
            Repr::Discrete { dense, sparse } => {
                const I64_LIMIT: f64 = 9_223_372_036_854_775_808.0; // 2^63
                // Also rejects NaN.
                if !(-I64_LIMIT..I64_LIMIT).contains(&key) || key.fract() != 0.0 {
                    return [0; 4];
                }
                let k = key as i64;
                match u8::try_from(k) {
                    Ok(byte) => dense.rgba(byte),
                    Err(_) => sparse.get(&k).copied().unwrap_or([0; 4]),
                }
            }
            Repr::Linear { stops, interp } => lerp_stops(stops, interp, key),
            Repr::Intervals(spans) => spans
                .iter()
                .rev()
                .find(|&&(lo, hi, _)| key >= lo && key < hi)
                .map_or([0; 4], |&(_, _, rgba)| rgba),
        }
    }

    /// The representation, read-only.
    #[inline]
    pub fn view(&self) -> ColormapView<'_> {
        match &self.repr {
            Repr::Discrete { dense, sparse } => ColormapView::Discrete { dense, sparse },
            Repr::Linear { stops, interp } => ColormapView::Linear {
                stops,
                space: match interp {
                    Interp::Srgb => ColormapSpace::Srgb,
                    Interp::Oklab(_) => ColormapSpace::Oklab,
                },
            },
            Repr::Intervals(spans) => ColormapView::Intervals(spans),
        }
    }

    /// The 256-entry table when this is a discrete map whose keys all lie in `0..=255`, so
    /// that a byte raster can be coloured by indexing (or encoded as an indexed PNG).
    #[inline]
    pub fn as_byte_lut(&self) -> Option<&ColormapLut> {
        match &self.repr {
            Repr::Discrete { dense, sparse } if sparse.is_empty() => Some(dense),
            _ => None,
        }
    }
}

/// `(x - lo) / (hi - lo)`. Ordinary differences are used when the span is finite (halving
/// would underflow subnormal spans); otherwise both are halved, which is exact and keeps the
/// span of extreme finite endpoints (e.g. -1.7e308..1.7e308) from overflowing.
#[inline]
fn ratio(x: f64, lo: f64, hi: f64) -> f64 {
    let span = hi - lo;
    if span.is_finite() {
        (x - lo) / span
    } else {
        (x * 0.5 - lo * 0.5) / (hi * 0.5 - lo * 0.5)
    }
}

/// Blend between the stops enclosing `x` (finite, strictly increasing, non-empty `stops`).
#[inline]
fn lerp_stops(stops: &[(f64, [u8; 4])], interp: &Interp, x: f64) -> [u8; 4] {
    let last = stops.len() - 1;
    if x <= stops[0].0 {
        return stops[0].1;
    }
    if x >= stops[last].0 {
        return stops[last].1;
    }
    let hi = stops.partition_point(|&(k, _)| k < x);
    if hi == 0 {
        // Only reachable for NaN `x`.
        return stops[0].1;
    }
    let ((k0, c0), (k1, c1)) = (stops[hi - 1], stops[hi]);
    let t = ratio(x, k0, k1).clamp(0.0, 1.0) as f32;
    let lerp_ch = |a: u8, b: u8| -> u8 {
        (f32::from(a) + t * (f32::from(b) - f32::from(a)))
            .round()
            .clamp(0.0, 255.0) as u8
    };
    match interp {
        Interp::Srgb => std::array::from_fn(|ch| lerp_ch(c0[ch], c1[ch])),
        Interp::Oklab(lab) => {
            let (p, q) = (lab[hi - 1], lab[hi]);
            let [r, g, b] =
                crate::oklab::oklab_to_srgb(std::array::from_fn(|k| p[k] + t * (q[k] - p[k])));
            [r, g, b, lerp_ch(c0[3], c1[3])]
        }
    }
}

/// A linear map from a value range `[min, max]` onto `0.0..=255.0` (rio-tiler's `rescale`),
/// kept separate from the colormap it feeds.
///
/// ```
/// use cmaps::Rescale;
///
/// let r = Rescale::new(0.0, 1000.0);
/// assert_eq!(r.to_byte(500.0), 127.5);
/// assert_eq!(r.to_byte(-5.0), 0.0);
/// assert_eq!(r.to_index(500.0), 127);
/// ```
#[derive(Debug, Clone, Copy)]
pub struct Rescale {
    min: f64,
    max: f64,
    /// Precomputed `255.0 / (max - min)` on the normal fast path; `0.0` when `min == max` or
    /// either bound is non-finite; `f64::INFINITY` when finite distinct bounds need the
    /// overflow/subnormal-safe `ratio` fallback.
    scale: f64,
}

impl PartialEq for Rescale {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.min == other.min && self.max == other.max
    }
}

impl Rescale {
    /// Map `min` to `0.0` and `max` to `255.0`. `min > max` gives a reversed scale.
    ///
    /// Degenerate ranges — an empty range (`min == max`) or any non-finite bound (`NaN`,
    /// `±Infinity`) — map every input value consistently to `0.0` (index `0`).
    #[inline(always)]
    pub fn new(min: f64, max: f64) -> Self {
        let scale = if !min.is_finite() || !max.is_finite() || min == max {
            0.0
        } else {
            let s = 255.0 / (max - min);
            if s.is_finite() && s != 0.0 {
                s
            } else {
                f64::INFINITY
            }
        };
        Self { min, max, scale }
    }

    /// The value mapped to `0.0`.
    #[inline(always)]
    pub const fn min(&self) -> f64 {
        self.min
    }

    /// The value mapped to `255.0`.
    #[inline(always)]
    pub const fn max(&self) -> f64 {
        self.max
    }

    /// `v` mapped into `0.0..=255.0` (clamped) in double precision.
    ///
    /// Endpoints map exactly, extreme finite ranges do not overflow, and normal finite ranges
    /// multiply by a precomputed reciprocal instead of dividing per pixel. Degenerate ranges
    /// (`min == max` or non-finite bounds) return `0.0`; for finite distinct bounds, `NaN`
    /// input stays `NaN`.
    #[inline]
    pub fn to_byte(&self, v: f64) -> f64 {
        if self.scale == 0.0 {
            return 0.0;
        }
        if self.scale.is_finite() {
            if self.min < self.max {
                if v <= self.min {
                    return 0.0;
                }
                if v >= self.max {
                    return 255.0;
                }
            } else {
                if v >= self.min {
                    return 0.0;
                }
                if v <= self.max {
                    return 255.0;
                }
            }
            ((v - self.min) * self.scale).clamp(0.0, 255.0)
        } else {
            (ratio(v, self.min, self.max) * 255.0).clamp(0.0, 255.0)
        }
    }

    /// [`Self::to_byte`] truncated to a byte, as rio-tiler casts a rescaled array to `uint8`
    /// (`NaN` gives `0`). Use it to index a [`ColormapLut`] or a discrete [`CustomColormap`].
    #[inline]
    pub fn to_index(&self, v: f64) -> u8 {
        self.to_byte(v) as u8
    }
}

/// Colour space in which linear ramps are interpolated.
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
    type Err = ColormapError;

    /// `srgb` or `oklab`, trimmed and case-insensitive; anything else is
    /// [`ColormapErrorKind::UnknownName`].
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let trimmed = s.trim();
        if trimmed.eq_ignore_ascii_case("srgb") {
            Ok(Self::Srgb)
        } else if trimmed.eq_ignore_ascii_case("oklab") {
            Ok(Self::Oklab)
        } else {
            let shown: String = trimmed.chars().take(64).collect();
            Err(ColormapError::new(
                ColormapErrorKind::UnknownName,
                format!("unknown colormap space '{shown}' (expected srgb or oklab)"),
            ))
        }
    }
}

#[cfg(feature = "json")]
pub use json::JsonKind;

#[cfg(test)]
mod tests;
