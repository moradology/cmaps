//! Custom colormaps (discrete, linear, interval), interpolation spaces, and rescaling.

use crate::error::{ColormapError, ColormapErrorKind};
use crate::lut::ColormapLut;
use std::collections::{BTreeSet, HashMap};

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
/// // Rescaled lookup: map raw values into 0..=255 and look up in one call.
/// let classes = CustomColormap::discrete([(0, [0, 0, 0, 255]), (255, [255, 255, 255, 255])])?;
/// let rescale = Rescale::new(0.0, 4000.0);
/// assert_eq!(classes.color_at_rescaled(4000.0, rescale), [255; 4]);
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
    Intervals(Intervals),
}

/// Interval spans as given, plus a flattened lookup table built from them.
///
/// `bounds` holds the distinct, ascending, non-NaN span bounds.
/// `colors[j]` is the colour of keys with exactly `j` bounds `<= key`: `colors[0]` (below every
/// bound) and `colors[bounds.len()]` (at or above the last) are transparent, and
/// `colors[j]` is the last-wins colour of `[bounds[j - 1], bounds[j])` otherwise. NaN has no
/// bound `<= key`, so it lands in `colors[0]`.
#[derive(Debug, Clone, PartialEq)]
struct Intervals {
    spans: Vec<(f64, f64, [u8; 4])>,
    bounds: Vec<f64>,
    colors: Vec<[u8; 4]>,
}

impl Intervals {
    /// `spans` must have strictly increasing bounds within each pair.
    fn new(spans: Vec<(f64, f64, [u8; 4])>) -> Self {
        // `+ 0.0` canonicalises -0.0, which compares equal to 0.0.
        let mut bounds: Vec<f64> = spans
            .iter()
            .flat_map(|&(lo, hi, _)| [lo + 0.0, hi + 0.0])
            .collect();
        bounds.sort_by(f64::total_cmp);
        bounds.dedup();
        let index = |x: f64| bounds.partition_point(|&b| b < x + 0.0);
        // Spans opening / closing at each bound, swept left to right with the set of open
        // spans; the highest input index among them is the last match.
        let mut opens = vec![Vec::new(); bounds.len()];
        let mut closes = vec![Vec::new(); bounds.len()];
        for (i, &(lo, hi, _)) in spans.iter().enumerate() {
            opens[index(lo)].push(i);
            closes[index(hi)].push(i);
        }
        let mut open = BTreeSet::new();
        let mut colors = vec![[0u8; 4]; bounds.len() + 1];
        for k in 0..bounds.len() {
            for &i in &closes[k] {
                open.remove(&i);
            }
            open.extend(opens[k].iter().copied());
            if let Some(&i) = open.last() {
                colors[k + 1] = spans[i].2;
            }
        }
        Self {
            spans,
            bounds,
            colors,
        }
    }

    #[inline]
    fn lookup(&self, key: f64) -> [u8; 4] {
        self.colors[self.bounds.partition_point(|&b| b <= key)]
    }

    #[inline]
    fn lookup_i64(&self, key: i64) -> [u8; 4] {
        self.colors[self
            .bounds
            .partition_point(|&b| cmp_i64_f64(key, b).is_ge())]
    }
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
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum ColormapView<'a> {
    /// Exact class lookup.
    Discrete {
        /// Colours for keys `0..=255`; unset keys are transparent black.
        dense: &'a ColormapLut,
        /// Colours for integer keys outside `0..=255` (never keys inside that range).
        sparse: DiscreteSparse<'a>,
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

/// Read-only view of a discrete map's colours for integer keys outside `0..=255`.
///
/// Opaque so the backing storage can change without breaking callers. Never contains keys in
/// `0..=255`; those live in the dense [`ColormapLut`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiscreteSparse<'a> {
    map: &'a HashMap<i64, [u8; 4]>,
}

impl<'a> DiscreteSparse<'a> {
    /// The colour for `key`, if it is a class key outside `0..=255`.
    #[must_use]
    pub fn get(&self, key: i64) -> Option<[u8; 4]> {
        self.map.get(&key).copied()
    }

    /// Number of sparse entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// Whether there are no sparse entries (the map is fully described by the dense table).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// `(key, rgba)` entries in unspecified order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (i64, [u8; 4])> + 'a {
        (*self).into_iter()
    }
}

/// Iterator over sparse class keys and their colours in unspecified order.
#[derive(Debug, Clone)]
pub struct DiscreteSparseIter<'a>(std::collections::hash_map::Iter<'a, i64, [u8; 4]>);

impl Iterator for DiscreteSparseIter<'_> {
    type Item = (i64, [u8; 4]);

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next().map(|(&key, &color)| (key, color))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl ExactSizeIterator for DiscreteSparseIter<'_> {}

impl<'a> IntoIterator for DiscreteSparse<'a> {
    type Item = (i64, [u8; 4]);
    type IntoIter = DiscreteSparseIter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        DiscreteSparseIter(self.map.iter())
    }
}

impl<'a> IntoIterator for &DiscreteSparse<'a> {
    type Item = (i64, [u8; 4]);
    type IntoIter = DiscreteSparseIter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        (*self).into_iter()
    }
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
    /// Bounds memory and construction cost (interval lookup itself is `O(log n)`).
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
    /// key repeats, the last stop wins (matching [`Self::discrete`] and [`Self::intervals`]).
    /// Keys below the first stop take its colour, keys above the last take the last one's.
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
        // Stable sort preserves input order for equal keys; overwrite `earlier` so the last stop
        // wins, consistent with `discrete` and `intervals`.
        stops.dedup_by(|later, earlier| {
            if later.0 == earlier.0 {
                *earlier = *later;
                true
            } else {
                false
            }
        });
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
    /// for more than [`Self::MAX_ENTRIES`], and [`ColormapErrorKind::InvalidEntry`] unless
    /// every span satisfies `min < max` (excluding NaN).
    pub fn intervals(
        spans: impl IntoIterator<Item = (f64, f64, [u8; 4])>,
    ) -> Result<Self, ColormapError> {
        let spans = collect_capped(spans, "interval colormap")?;
        if !spans.iter().all(|(lo, hi, _)| lo < hi) {
            return Err(ColormapError::new(
                ColormapErrorKind::InvalidEntry,
                "interval bounds must satisfy min < max",
            ));
        }
        Ok(Self {
            repr: Repr::Intervals(Intervals::new(spans)),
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
    ///   a class, are transparent black. For a rescaled lookup prefer [`Self::color_at_rescaled`].
    /// * Linear: blended between the enclosing stops, clamped to the end colours; a NaN key is
    ///   transparent black.
    /// * Intervals: the last span with `min <= key < max`, else transparent black.
    ///
    /// # Integer keys beyond `2^53`
    ///
    /// An `f64` represents every integer only up to `|key| <= 2^53`
    /// (9_007_199_254_740_992). Past that, neighbouring `i64` keys round to the same `f64`
    /// (`i64::MAX as f64` is `2^63`, which is not an `i64` at all), so a cast key can select a
    /// neighbouring class or none. This method never rounds: it looks up exactly the integer
    /// `key` holds. Use [`Self::color_at_i64`] to look up an `i64` key without the cast.
    #[inline]
    pub fn color_at(&self, key: f64) -> [u8; 4] {
        match &self.repr {
            Repr::Discrete { dense, sparse } => discrete_lookup(dense, sparse, key),
            Repr::Linear { stops, interp } => lerp_stops(stops, interp, key),
            Repr::Intervals(spans) => spans.lookup(key),
        }
    }

    /// The colour for the integer `key`, compared exactly (no `i64 -> f64` rounding).
    ///
    /// Agrees with `self.color_at(key as f64)` whenever `|key| <= 2^53`, where the cast is
    /// exact. Beyond that:
    ///
    /// * Discrete: exact match over the whole `i64` range, so adjacent keys such as `2^53` and
    ///   `2^53 + 1`, or `i64::MAX - 1` and `i64::MAX`, stay distinct.
    /// * Intervals: `min <= key < max` is decided on the exact integer, so `i64::MAX` lies in
    ///   `[0.0, 2^63)` (the cast would round it up onto the excluded bound).
    /// * Linear: evaluated at `key as f64` (nearest representable key); a ramp is continuous,
    ///   so the rounding moves the result by at most the ramp's change over that step.
    ///
    /// ```
    /// use cmaps::CustomColormap;
    ///
    /// let big = 1i64 << 53;
    /// let classes = CustomColormap::discrete([(big, [1; 4]), (big + 1, [2; 4])])?;
    /// assert_eq!(classes.color_at_i64(big + 1), [2; 4]);
    /// assert_eq!(classes.color_at((big + 1) as f64), [1; 4]); // the cast rounded to 2^53
    /// # Ok::<(), cmaps::ColormapError>(())
    /// ```
    #[inline]
    pub fn color_at_i64(&self, key: i64) -> [u8; 4] {
        match &self.repr {
            Repr::Discrete { dense, sparse } => discrete_get(dense, sparse, key),
            Repr::Linear { stops, interp } => lerp_stops(stops, interp, key as f64),
            Repr::Intervals(spans) => spans.lookup_i64(key),
        }
    }

    /// Look up `v` after rescaling it into `0..=255` with `rescale`.
    ///
    /// * Discrete: indexes the dense `0..=255` table directly with `rescale.to_index(v)`
    ///   (matching rio-tiler's `uint8` truncation without a `u8 -> f64 -> i64 -> u8` round-trip).
    /// * Linear / Intervals: evaluates [`Self::color_at`] at `rescale.to_byte(v)`.
    #[inline]
    pub fn color_at_rescaled(&self, v: f64, rescale: Rescale) -> [u8; 4] {
        match &self.repr {
            Repr::Discrete { dense, .. } => dense.rgba(rescale.to_index(v)),
            Repr::Linear { stops, interp } => lerp_stops(stops, interp, rescale.to_byte(v)),
            Repr::Intervals(spans) => spans.lookup(rescale.to_byte(v)),
        }
    }

    /// Apply this colormap to a slice of `f32` values into `dst`, hoisting representation
    /// dispatch outside the pixel loop.
    ///
    /// Every element produces the same RGBA8 colour as `self.color_at(f64::from(v))`.
    ///
    /// # Panics
    ///
    /// Panics if `src.len() != dst.len()`.
    pub fn apply_f32(&self, src: &[f32], dst: &mut [[u8; 4]]) {
        assert_eq!(
            src.len(),
            dst.len(),
            "src length ({}) must equal dst length ({})",
            src.len(),
            dst.len()
        );
        match &self.repr {
            Repr::Discrete { dense, sparse } if sparse.is_empty() => {
                let table = dense.rgba_u32();
                for (&v, out) in src.iter().zip(dst.iter_mut()) {
                    let k = f64::from(v);
                    *out = if (0.0..=255.0).contains(&k) && k.fract() == 0.0 {
                        table[k as usize].to_le_bytes()
                    } else {
                        [0; 4]
                    };
                }
            }
            Repr::Discrete { dense, sparse } => {
                for (&v, out) in src.iter().zip(dst.iter_mut()) {
                    *out = discrete_lookup(dense, sparse, f64::from(v));
                }
            }
            Repr::Linear {
                stops,
                interp: Interp::Srgb,
            } => {
                for (&v, out) in src.iter().zip(dst.iter_mut()) {
                    *out = lerp_stops_srgb(stops, f64::from(v));
                }
            }
            Repr::Linear {
                stops,
                interp: Interp::Oklab(lab),
            } => {
                for (&v, out) in src.iter().zip(dst.iter_mut()) {
                    *out = lerp_stops_oklab(stops, lab, f64::from(v));
                }
            }
            Repr::Intervals(spans) => {
                for (&v, out) in src.iter().zip(dst.iter_mut()) {
                    *out = spans.lookup(f64::from(v));
                }
            }
        }
    }

    /// Apply this colormap with `rescale` to a slice of `f32` values into `dst`, hoisting
    /// representation dispatch outside the pixel loop.
    ///
    /// Every element produces the same RGBA8 colour as `self.color_at_rescaled(f64::from(v), rescale)`.
    ///
    /// # Panics
    ///
    /// Panics if `src.len() != dst.len()`.
    pub fn apply_f32_rescaled(&self, src: &[f32], rescale: Rescale, dst: &mut [[u8; 4]]) {
        assert_eq!(
            src.len(),
            dst.len(),
            "src length ({}) must equal dst length ({})",
            src.len(),
            dst.len()
        );
        match &self.repr {
            Repr::Discrete { dense, .. } => {
                let table = dense.rgba_u32();
                for (&v, out) in src.iter().zip(dst.iter_mut()) {
                    *out = table[usize::from(rescale.to_index(f64::from(v)))].to_le_bytes();
                }
            }
            Repr::Linear {
                stops,
                interp: Interp::Srgb,
            } => {
                for (&v, out) in src.iter().zip(dst.iter_mut()) {
                    *out = lerp_stops_srgb(stops, rescale.to_byte(f64::from(v)));
                }
            }
            Repr::Linear {
                stops,
                interp: Interp::Oklab(lab),
            } => {
                for (&v, out) in src.iter().zip(dst.iter_mut()) {
                    *out = lerp_stops_oklab(stops, lab, rescale.to_byte(f64::from(v)));
                }
            }
            Repr::Intervals(spans) => {
                for (&v, out) in src.iter().zip(dst.iter_mut()) {
                    *out = spans.lookup(rescale.to_byte(f64::from(v)));
                }
            }
        }
    }

    /// The representation, read-only.
    #[inline]
    pub fn view(&self) -> ColormapView<'_> {
        match &self.repr {
            Repr::Discrete { dense, sparse } => ColormapView::Discrete {
                dense,
                sparse: DiscreteSparse { map: sparse },
            },
            Repr::Linear { stops, interp } => ColormapView::Linear {
                stops,
                space: match interp {
                    Interp::Srgb => ColormapSpace::Srgb,
                    Interp::Oklab(_) => ColormapSpace::Oklab,
                },
            },
            Repr::Intervals(spans) => ColormapView::Intervals(&spans.spans),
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

/// `2^63`: the first `f64` above every `i64` (`-I64_LIMIT` is exactly `i64::MIN`).
const I64_LIMIT: f64 = 9_223_372_036_854_775_808.0;

/// Exact class lookup for an integer key.
#[inline]
fn discrete_get(dense: &ColormapLut, sparse: &HashMap<i64, [u8; 4]>, key: i64) -> [u8; 4] {
    match u8::try_from(key) {
        Ok(byte) => dense.rgba(byte),
        Err(_) => sparse.get(&key).copied().unwrap_or([0; 4]),
    }
}

#[inline]
fn discrete_lookup(dense: &ColormapLut, sparse: &HashMap<i64, [u8; 4]>, key: f64) -> [u8; 4] {
    // Also rejects NaN.
    if !(-I64_LIMIT..I64_LIMIT).contains(&key) || key.fract() != 0.0 {
        return [0; 4];
    }
    // Integral and in range, so the cast is exact.
    discrete_get(dense, sparse, key as i64)
}

/// Exact ordering of the integer `k` against a non-NaN `x`, without rounding `k` to `f64`.
#[inline]
fn cmp_i64_f64(k: i64, x: f64) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    if x >= I64_LIMIT {
        Ordering::Less
    } else if x < -I64_LIMIT {
        Ordering::Greater
    } else {
        // `x` is in `[-2^63, 2^63)`, so its floor converts to `i64` exactly.
        let floor = x.floor();
        k.cmp(&(floor as i64)).then(if x > floor {
            Ordering::Less
        } else {
            Ordering::Equal
        })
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

#[inline(always)]
fn lerp_ch(a: u8, b: u8, t: f64) -> u8 {
    (f64::from(a) + t * (f64::from(b) - f64::from(a)))
        .round()
        .clamp(0.0, 255.0) as u8
}

/// Blend between the stops enclosing `x` in sRGB.
#[inline]
fn lerp_stops_srgb(stops: &[(f64, [u8; 4])], x: f64) -> [u8; 4] {
    let last = stops.len() - 1;
    if x <= stops[0].0 {
        return stops[0].1;
    }
    if x >= stops[last].0 {
        return stops[last].1;
    }
    let hi = stops.partition_point(|&(k, _)| k < x);
    if hi == 0 {
        // Only reachable for NaN `x`: transparent, not an end colour.
        return [0; 4];
    }
    let ((k0, c0), (k1, c1)) = (stops[hi - 1], stops[hi]);
    if x == k1 {
        return c1;
    }
    let t = ratio(x, k0, k1).clamp(0.0, 1.0);
    std::array::from_fn(|ch| lerp_ch(c0[ch], c1[ch], t))
}

/// Blend between the stops enclosing `x` in OKLab.
#[inline]
fn lerp_stops_oklab(stops: &[(f64, [u8; 4])], lab: &[[f32; 3]], x: f64) -> [u8; 4] {
    let last = stops.len() - 1;
    if x <= stops[0].0 {
        return stops[0].1;
    }
    if x >= stops[last].0 {
        return stops[last].1;
    }
    let hi = stops.partition_point(|&(k, _)| k < x);
    if hi == 0 {
        // Only reachable for NaN `x`: transparent, not an end colour.
        return [0; 4];
    }
    let ((k0, c0), (k1, c1)) = (stops[hi - 1], stops[hi]);
    if x == k1 {
        return c1;
    }
    let t = ratio(x, k0, k1).clamp(0.0, 1.0);
    let (p, q) = (lab[hi - 1], lab[hi]);
    let [r, g, b] =
        crate::oklab::oklab_to_srgb(std::array::from_fn(|k| p[k] + t as f32 * (q[k] - p[k])));
    [r, g, b, lerp_ch(c0[3], c1[3], t)]
}

/// Blend between the stops enclosing `x` (finite, strictly increasing, non-empty `stops`).
#[inline]
fn lerp_stops(stops: &[(f64, [u8; 4])], interp: &Interp, x: f64) -> [u8; 4] {
    match interp {
        Interp::Srgb => lerp_stops_srgb(stops, x),
        Interp::Oklab(lab) => lerp_stops_oklab(stops, lab, x),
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
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rescale {
    min: f64,
    max: f64,
}

impl Rescale {
    /// Map `min` to `0.0` and `max` to `255.0`. `min > max` gives a reversed scale.
    ///
    /// Degenerate ranges — an empty range (`min == max`) or any non-finite bound (`NaN`,
    /// `±Infinity`) — map every input value consistently to `0.0` (index `0`).
    #[inline(always)]
    pub const fn new(min: f64, max: f64) -> Self {
        Self { min, max }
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
    /// Endpoints map exactly and extreme finite ranges do not overflow. Degenerate ranges
    /// (`min == max` or non-finite bounds) return `0.0`; for finite distinct bounds, `NaN`
    /// input stays `NaN`.
    #[inline]
    pub fn to_byte(&self, v: f64) -> f64 {
        if !self.min.is_finite() || !self.max.is_finite() || self.min == self.max {
            return 0.0;
        }
        let t = ratio(v, self.min, self.max);
        // A subnormal ratio can lose precision or round to zero before scaling.
        // For such tiny ratios the numerator is small enough to scale safely.
        let byte = if t.abs() < f64::MIN_POSITIVE && v != self.min {
            (v - self.min) * 255.0 / (self.max - self.min)
        } else {
            t * 255.0
        };
        byte.clamp(0.0, 255.0)
    }

    /// [`Self::to_byte`] truncated to a byte, as rio-tiler casts a rescaled array to `uint8`
    /// (`NaN` gives `0`). Use it to index a [`ColormapLut`] or a discrete [`CustomColormap`].
    ///
    /// Strictly interior values never prematurely round up to `255`, and values near any
    /// integer bin boundary are resolved against the exact rational `(v - min) / (max - min) * 255`.
    #[inline]
    pub fn to_index(&self, v: f64) -> u8 {
        if !self.min.is_finite() || !self.max.is_finite() || self.min == self.max || v.is_nan() {
            return 0;
        }
        let reversed = self.min > self.max;
        if (!reversed && v <= self.min) || (reversed && v >= self.min) {
            return 0;
        }
        if (!reversed && v >= self.max) || (reversed && v <= self.max) {
            return 255;
        }
        // Strictly interior: exact rational truncation lies in 0..=254.
        let approx = (ratio(v, self.min, self.max) * 255.0).clamp(0.0, 255.0);
        let k = (approx as u8).min(254);
        if (approx - approx.round()).abs() > 1e-9 && approx < 254.999_999_999 {
            return k;
        }
        to_index_exact_boundary(v, self.min, self.max, k, reversed)
    }
}

/// Decompose a finite `f64` into exact `(significand, exp)` such that `x == sig * 2^exp`
/// with `|sig| < 2^53` and `exp in -1074..=971`.
#[inline]
fn f64_to_sig_exp(x: f64) -> (i64, i32) {
    if x == 0.0 {
        return (0, 0);
    }
    let bits = x.to_bits();
    let neg = (bits >> 63) != 0;
    let exp_bits = ((bits >> 52) & 0x7ff) as i32;
    let frac = bits & ((1u64 << 52) - 1);
    let (mut sig, exp) = if exp_bits == 0 {
        (frac as i64, -1074)
    } else {
        ((frac | (1u64 << 52)) as i64, exp_bits - 1075)
    };
    if neg {
        sig = -sig;
    }
    (sig, exp)
}

/// Exact sign of `acc * 2^e_acc + m * 2^e_m` given `e_acc >= e_m` and `|m| < 2^61`.
#[inline]
fn cmp_two_terms(acc: i128, e_acc: i32, m: i64, e_m: i32) -> std::cmp::Ordering {
    if acc == 0 {
        return m.cmp(&0);
    }
    if m == 0 {
        return acc.cmp(&0);
    }
    let shift = e_acc - e_m;
    if shift >= 62 || acc.unsigned_abs() >= (1u128 << 62) {
        return acc.cmp(&0);
    }
    ((acc << shift) + i128::from(m)).cmp(&0)
}

/// Exact comparison of `(v - min) / (max - min) * 255` against integer `k` for strictly
/// interior finite `v` (`min < v < max`, or `max < v < min` when `reversed`).
///
/// Uses the identity:
/// `255 * (v - min) - k * (max - min) = 255 * v + (k - 255) * min - k * max`.
fn rescale_cmp_index(v: f64, min: f64, max: f64, k: u8, reversed: bool) -> std::cmp::Ordering {
    let k_i64 = i64::from(k);
    let (sv, ev) = f64_to_sig_exp(v);
    let (smin, emin) = f64_to_sig_exp(min);
    let (smax, emax) = f64_to_sig_exp(max);

    // Each coefficient has |c| <= 255, so |c * sig| < 2^61 (no i64 overflow).
    let raw = [
        (sv * 255, ev),
        (smin * (k_i64 - 255), emin),
        (smax * (-k_i64), emax),
    ];
    let mut terms = [(0i64, 0i32); 3];
    let mut len = 0usize;
    for t in raw {
        if t.0 != 0 {
            terms[len] = t;
            len += 1;
        }
    }
    // Sort non-zero terms by exponent descending.
    for i in 1..len {
        let mut j = i;
        while j > 0 && terms[j - 1].1 < terms[j].1 {
            terms.swap(j - 1, j);
            j -= 1;
        }
    }

    let ord = match len {
        0 => std::cmp::Ordering::Equal,
        1 => terms[0].0.cmp(&0),
        2 => cmp_two_terms(i128::from(terms[0].0), terms[0].1, terms[1].0, terms[1].1),
        _ => {
            let shift01 = terms[0].1 - terms[1].1;
            if shift01 >= 63 {
                terms[0].0.cmp(&0)
            } else {
                let acc = (i128::from(terms[0].0) << shift01) + i128::from(terms[1].0);
                cmp_two_terms(acc, terms[1].1, terms[2].0, terms[2].1)
            }
        }
    };
    if reversed { ord.reverse() } else { ord }
}

/// Cold exact-rational adjustment when `approx` is near an integer boundary.
#[cold]
#[inline(never)]
fn to_index_exact_boundary(v: f64, min: f64, max: f64, mut k: u8, reversed: bool) -> u8 {
    while k > 0 && rescale_cmp_index(v, min, max, k, reversed).is_lt() {
        k -= 1;
    }
    while k < 254 && rescale_cmp_index(v, min, max, k + 1, reversed).is_ge() {
        k += 1;
    }
    k
}

/// Colour space in which linear ramps are interpolated.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ColormapSpace {
    /// Per-channel sRGB lerp (TiTiler default).
    #[default]
    Srgb,
    /// Perceptual OKLab interpolation with gamut clipping.
    Oklab,
}

impl ColormapSpace {
    /// Canonical lowercase name (`"srgb"` or `"oklab"`).
    #[inline]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Srgb => "srgb",
            Self::Oklab => "oklab",
        }
    }

    /// Parse a colormap space name (convenience wrapper over [`std::str::FromStr`]).
    #[inline]
    pub fn parse(s: &str) -> Result<Self, ColormapError> {
        s.parse()
    }
}

impl AsRef<str> for ColormapSpace {
    #[inline]
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl std::fmt::Display for ColormapSpace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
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
