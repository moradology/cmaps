//! The 256-entry colormap lookup table shared by named and custom colormaps, and the palette
//! used to encode it as an indexed PNG with a transparent nodata entry.

use std::sync::OnceLock;

use crate::{ColorFormula, Rescale, Rounding, Transparent};

/// L1-resident 256-entry colormap LUT, held as packed RGBA8 and as opaque RGB8.
///
/// Both views are built together by the constructors and are read-only afterwards, so they cannot
/// disagree. The [`NodataPalette`] (used only for indexed PNG encoding) is computed lazily on
/// first call to [`Self::nodata_palette`].
///
/// ```
/// use cmaps::ColormapLut;
///
/// let mut table = [[0u8; 3]; 256];
/// table[7] = [1, 2, 3];
/// let lut = ColormapLut::from_rgb(&table);
/// assert_eq!(lut.rgba_at(7), [1, 2, 3, 255]);
/// assert_eq!(lut.rgb_at(7), [1, 2, 3]);
/// assert_eq!(lut.rgb_table()[7], [1, 2, 3]);
/// assert_eq!(lut.rgba_table()[7], [1, 2, 3, 255]);
/// assert_eq!(lut.rgba_u32()[7], u32::from_le_bytes([1, 2, 3, 255]));
/// ```
#[repr(align(64))]
pub struct ColormapLut {
    /// Little-endian packed RGBA8 per entry (`u32::from_le_bytes([r, g, b, a])`).
    rgba_u32: [u32; 256],
    /// RGB8 per entry, matching the first three bytes of `rgba_u32`.
    rgb: [[u8; 3]; 256],
    /// Unpacked RGBA8 table derived from `rgba_u32`, initialized lazily on first request.
    rgba: OnceLock<Box<[[u8; 4]; 256]>>,
    /// Indexed-PNG palette derived from `rgb`, initialized lazily on first request.
    nodata: OnceLock<Box<NodataPalette>>,
}

impl Clone for ColormapLut {
    fn clone(&self) -> Self {
        Self {
            rgba_u32: self.rgba_u32,
            rgb: self.rgb,
            rgba: OnceLock::new(),
            nodata: OnceLock::new(),
        }
    }
}

impl PartialEq for ColormapLut {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.rgba_u32 == other.rgba_u32
    }
}

impl Eq for ColormapLut {}

impl std::hash::Hash for ColormapLut {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.rgba_u32.hash(state);
    }
}

impl std::fmt::Debug for ColormapLut {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ColormapLut")
            .field("first", &self.rgba_at(0))
            .field("last", &self.rgba_at(255))
            .finish_non_exhaustive()
    }
}

impl ColormapLut {
    /// Build a LUT from 256 straight-alpha RGBA entries.
    pub fn from_rgba(table: &[[u8; 4]; 256]) -> Self {
        let rgba_u32 = table.map(u32::from_le_bytes);
        let rgb = table.map(|[r, g, b, _]| [r, g, b]);
        Self {
            rgba_u32,
            rgb,
            rgba: OnceLock::new(),
            nodata: OnceLock::new(),
        }
    }

    /// Build a LUT by calling `f` for each index `0..=255` in ascending order.
    ///
    /// ```
    /// use cmaps::ColormapLut;
    /// let lut = ColormapLut::from_fn(|i| [i, 255 - i, 0, 255]);
    /// assert_eq!(lut.rgba_at(10), [10, 245, 0, 255]);
    /// ```
    pub fn from_fn(mut f: impl FnMut(u8) -> [u8; 4]) -> Self {
        let mut table = [[0u8; 4]; 256];
        for (i, e) in (0..=255u8).zip(table.iter_mut()) {
            *e = f(i);
        }
        Self::from_rgba(&table)
    }

    /// Build an opaque LUT (alpha 255 everywhere) from 256 RGB entries.
    pub fn from_rgb(table: &[[u8; 3]; 256]) -> Self {
        Self {
            rgba_u32: table.map(|[r, g, b]| u32::from_le_bytes([r, g, b, 255])),
            rgb: *table,
            rgba: OnceLock::new(),
            nodata: OnceLock::new(),
        }
    }

    /// Build a new LUT by applying `f` to every one of the 256 RGBA entries, in index order.
    ///
    /// ```
    /// use cmaps::ColormapLut;
    /// let lut = ColormapLut::from_rgb(&[[10, 20, 30]; 256]);
    /// let inv = lut.map(|[r, g, b, a]| [255 - r, 255 - g, 255 - b, a]);
    /// assert_eq!(inv.rgba_at(0), [245, 235, 225, 255]);
    /// ```
    pub fn map(&self, mut f: impl FnMut([u8; 4]) -> [u8; 4]) -> Self {
        Self::from_rgba(&self.rgba_u32.map(|p| f(p.to_le_bytes())))
    }

    /// A LUT with entry order reversed: `out[i] == self[255 - i]`.
    ///
    /// This is exact index reversal of the 256 baked entries. It is not guaranteed to be
    /// identical to every `*_r` built-in table, which may be generated or sampled separately.
    ///
    /// ```
    /// use cmaps::ColormapLut;
    /// let lut = ColormapLut::from_rgb(&std::array::from_fn(|i| [i as u8; 3]));
    /// assert_eq!(lut.reversed().rgba_at(0), lut.rgba_at(255));
    /// assert_eq!(lut.reversed().reversed(), lut);
    /// ```
    pub fn reversed(&self) -> Self {
        let mut t = self.rgba_u32;
        t.reverse();
        Self::from_rgba(&t.map(u32::to_le_bytes))
    }

    /// Fold a [`ColorFormula`] into the table, so grading a raster costs the same as plain
    /// colormapping. Equivalent, byte for byte, to `apply_u8_to_rgba` followed by
    /// [`ColorFormula::apply_rgba`] with [`Transparent::Skip`]: alpha-0 entries are left as is
    /// and alpha is never changed.
    ///
    /// ```
    /// use cmaps::{ColorFormula, ColormapLut, Transparent};
    /// let f: ColorFormula = "Gamma RGB 1.5".parse().unwrap();
    /// let lut = ColormapLut::from_rgb(&[[128, 64, 32]; 256]);
    /// let graded = lut.graded(&f);
    /// let mut px = [lut.rgba_at(100)];
    /// f.apply_rgba(&mut px, Transparent::Skip);
    /// assert_eq!(graded.rgba_at(100), px[0]);
    /// ```
    pub fn graded(&self, formula: &ColorFormula) -> Self {
        let mut t = self.rgba_u32.map(u32::to_le_bytes);
        formula.apply_rgba(&mut t, Transparent::Skip);
        Self::from_rgba(&t)
    }

    /// Packed RGBA8 entries (`u32::from_le_bytes([r, g, b, a])`). Hoist the reference out of
    /// hot loops; indexing with a `u8` cast to `usize` needs no bounds check.
    #[inline(always)]
    pub fn rgba_u32(&self) -> &[u32; 256] {
        &self.rgba_u32
    }

    /// Unpacked RGBA8 entries, initialized lazily on first call.
    #[inline]
    pub fn rgba_table(&self) -> &[[u8; 4]; 256] {
        self.rgba
            .get_or_init(|| Box::new(self.rgba_u32.map(u32::to_le_bytes)))
    }

    /// RGB8 entries (the first three bytes of each [`Self::rgba_u32`] entry).
    #[inline(always)]
    pub fn rgb_table(&self) -> &[[u8; 3]; 256] {
        &self.rgb
    }

    /// The RGBA8 entry for byte `i`.
    #[inline(always)]
    pub fn rgba_at(&self, i: u8) -> [u8; 4] {
        self.rgba_u32[usize::from(i)].to_le_bytes()
    }

    /// The RGB8 entry for byte `i`.
    #[inline(always)]
    pub fn rgb_at(&self, i: u8) -> [u8; 3] {
        self.rgb[usize::from(i)]
    }

    /// Map each byte in `src` to its RGBA8 colour in `dst`.
    ///
    /// # Panics
    ///
    /// Panics if `src.len() != dst.len()`.
    #[inline]
    pub fn apply_u8_to_rgba(&self, src: &[u8], dst: &mut [[u8; 4]]) {
        assert_eq!(
            src.len(),
            dst.len(),
            "src length ({}) must equal dst length ({})",
            src.len(),
            dst.len()
        );
        let table = &self.rgba_u32;
        for (&v, out) in src.iter().zip(dst.iter_mut()) {
            *out = table[usize::from(v)].to_le_bytes();
        }
    }

    /// Rescale each `f32` in `src` and map it to its RGBA8 colour in `dst`.
    ///
    /// Writes four consecutive RGBA bytes per pixel without allocating. Non-finite
    /// values become transparent black. Finite values widen to `f64` and select the
    /// index [`Rescale::to_index`] gives (no endpoint snapping), so `rescale`'s
    /// [`Rounding`] applies.
    ///
    /// ```
    /// use cmaps::{ColormapLut, Rescale, Rounding};
    /// let lut = ColormapLut::from_fn(|i| [i, i, i, 255]);
    /// let mut dst = [0xff; 12];
    /// let r = Rescale::new(0.0, 255.0);
    /// lut.apply_f32(&[f32::NAN, 10.0, 10.5], r, &mut dst);
    /// assert_eq!(dst, [0, 0, 0, 0, 10, 10, 10, 255, 11, 11, 11, 255]);
    /// lut.apply_f32(&[10.5], r.with_rounding(Rounding::Truncate), &mut dst[..4]);
    /// assert_eq!(dst[..4], [10, 10, 10, 255]);
    /// ```
    ///
    /// # Panics
    ///
    /// Panics unless `dst.len() == 4 * src.len()`.
    #[inline]
    pub fn apply_f32(&self, src: &[f32], rescale: Rescale, dst: &mut [u8]) {
        assert_eq!(
            4 * src.len(),
            dst.len(),
            "four bytes per pixel must equal dst length"
        );
        // One copy of the pixel loop per rounding, so no pixel re-checks the mode.
        match rescale.rounding() {
            Rounding::Nearest => {
                self.apply_rescaled(src, rescale.with_rounding(Rounding::Nearest), dst)
            }
            Rounding::Truncate => {
                self.apply_rescaled(src, rescale.with_rounding(Rounding::Truncate), dst)
            }
            Rounding::TruncateF32 => {
                self.apply_rescaled(src, rescale.with_rounding(Rounding::TruncateF32), dst)
            }
        }
    }

    /// The pixel loop of [`Self::apply_f32`], inlined into each of its arms so
    /// `rescale.rounding()` is a constant there.
    #[inline(always)]
    fn apply_rescaled(&self, src: &[f32], rescale: Rescale, dst: &mut [u8]) {
        for (&v, out) in src.iter().zip(dst.as_chunks_mut::<4>().0) {
            *out = if v.is_finite() {
                self.rgba_at(rescale.to_index(f64::from(v)))
            } else {
                [0; 4]
            };
        }
    }

    /// Map each byte in `src` to its RGB8 colour in `dst`.
    ///
    /// # Panics
    ///
    /// Panics if `src.len() != dst.len()`.
    #[inline]
    pub fn apply_u8_to_rgb(&self, src: &[u8], dst: &mut [[u8; 3]]) {
        assert_eq!(
            src.len(),
            dst.len(),
            "src length ({}) must equal dst length ({})",
            src.len(),
            dst.len()
        );
        let table = &self.rgb;
        for (&v, out) in src.iter().zip(dst.iter_mut()) {
            *out = table[usize::from(v)];
        }
    }

    /// The indexed-PNG palette of this LUT with a transparent nodata entry, computed lazily on
    /// first call.
    #[inline]
    pub fn nodata_palette(&self) -> &NodataPalette {
        self.nodata
            .get_or_init(|| Box::new(NodataPalette::from_rgb(&self.rgb)))
    }
}

/// The palette of an indexed PNG with empty (nodata) pixels: index 0 is left for nodata
/// (transparent via `tRNS`) and the 256 colormap entries share the other 255 indices.
///
/// One entry, the *merged* one, shares the index of the entry before it, chosen as the
/// adjacent pair nearest in colour. The picture is exact for colormaps that repeat a colour
/// next to itself and otherwise draws one entry with its neighbour's colour (one step of one
/// channel for most maps). [`NodataPalette::index`] places a byte value.
///
/// ```
/// use cmaps::NodataPalette;
///
/// let gray: [[u8; 3]; 256] = std::array::from_fn(|i| [i as u8; 3]);
/// let pal = NodataPalette::from_rgb(&gray);
/// for v in 0..=255u8 {
///     let i = usize::from(pal.index(v));
///     assert_ne!(i, 0, "index 0 is reserved for nodata");
///     assert!(pal.plte()[3 * i].abs_diff(v) <= 1, "exact but for the merged entry");
/// }
/// ```
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct NodataPalette {
    plte: [u8; 768],
    merged: u8,
}

impl std::fmt::Debug for NodataPalette {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NodataPalette")
            .field("merged", &self.merged)
            .finish_non_exhaustive()
    }
}

impl NodataPalette {
    /// Build the palette for a 256-entry RGB table.
    pub fn from_rgb(table: &[[u8; 3]; 256]) -> Self {
        let step = |i: usize| -> u32 {
            (0..3)
                .map(|k| u32::from(table[i - 1][k].abs_diff(table[i][k])).pow(2))
                .sum()
        };
        // `min_by_key` keeps the first minimum; `1..256` is never empty.
        let merged = (1..256).min_by_key(|i| step(*i)).unwrap_or(1) as u8;
        let mut pal = Self {
            plte: [0u8; 768],
            merged,
        };
        for v in (0..=255u8).filter(|v| *v != merged) {
            let at = usize::from(pal.index(v)) * 3;
            pal.plte[at..at + 3].copy_from_slice(&table[usize::from(v)]);
        }
        pal
    }

    /// The `PLTE` chunk payload: 256 RGB triples, entry 0 being the nodata slot (black).
    #[inline(always)]
    pub fn plte(&self) -> &[u8; 768] {
        &self.plte
    }

    /// The palette index (`1..=255`) of byte value `v`. Branch-free arithmetic rather than a
    /// table, so loops that call it stay vectorised.
    #[inline(always)]
    pub fn index(&self, v: u8) -> u8 {
        v + u8::from(v < self.merged)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_fn_builds_in_index_order() {
        let lut = ColormapLut::from_fn(|i| [i, 1, 2, 3]);
        for i in 0..=255u8 {
            assert_eq!(lut.rgba_at(i), [i, 1, 2, 3]);
        }
    }

    #[test]
    fn apply_f32_nodata_and_finite() {
        let lut = ColormapLut::from_fn(|i| [i, 0, 0, 255]);
        let rs = Rescale::new(-1.0, 1.0);
        let nd = [0; 4];
        let src = [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            -1.0,
            -0.3,
            0.0,
            0.7,
            1.0,
            5.0,
        ];
        let mut dst = [[1u8; 4]; 9];
        lut.apply_f32(&src, rs, dst.as_flattened_mut());
        for (i, &v) in src.iter().enumerate() {
            let want = if v.is_finite() {
                lut.rgba_at(rs.to_index(f64::from(v)))
            } else {
                nd
            };
            assert_eq!(dst[i], want, "index {i}");
        }
        assert_eq!(dst[0], nd);
        assert_eq!(dst[1], nd);
        assert_eq!(dst[2], nd);
        assert_eq!(dst[5], lut.rgba_at(128));
    }

    #[test]
    #[should_panic(expected = "must equal dst length")]
    fn apply_f32_length_mismatch_panics() {
        let lut = ColormapLut::from_fn(|_| [0; 4]);
        lut.apply_f32(&[0.0], Rescale::new(0.0, 1.0), &mut [0; 5]);
    }

    #[test]
    fn nodata_palette_reserves_index_zero_and_places_every_byte() {
        // A ramp whose only repeated neighbour is at 100/101.
        let mut table: [[u8; 3]; 256] = std::array::from_fn(|i| [i as u8, 0, 255 - i as u8]);
        table[101] = table[100];
        let lut = ColormapLut::from_rgb(&table);
        let pal = lut.nodata_palette();
        assert_eq!(pal.merged, 101);
        assert_eq!(&pal.plte()[..3], &[0, 0, 0]);
        for v in 0..=255u8 {
            let i = usize::from(pal.index(v));
            assert!((1..=255).contains(&i));
            // Exact: the merged entry repeats its predecessor's colour.
            assert_eq!(pal.plte()[3 * i..3 * i + 3], table[usize::from(v)], "{v}");
        }
        assert_eq!(pal.index(100), pal.index(101));
    }

    #[test]
    fn views_agree() {
        let table: [[u8; 4]; 256] = std::array::from_fn(|i| [i as u8, 1, 2, (i / 2) as u8]);
        let lut = ColormapLut::from_rgba(&table);
        for i in 0..=255u8 {
            let [r, g, b, a] = table[usize::from(i)];
            assert_eq!(lut.rgba_at(i), [r, g, b, a]);
            assert_eq!(lut.rgba_table()[usize::from(i)], [r, g, b, a]);
            assert_eq!(lut.rgb_table()[usize::from(i)], [r, g, b]);
            assert_eq!(lut.rgb_at(i), [r, g, b]);
        }
        let src: Vec<u8> = (0..=255u8).collect();
        let mut rgba_out = vec![[0u8; 4]; 256];
        let mut rgb_out = vec![[0u8; 3]; 256];
        lut.apply_u8_to_rgba(&src, &mut rgba_out);
        lut.apply_u8_to_rgb(&src, &mut rgb_out);
        assert_eq!(rgba_out.as_slice(), lut.rgba_table().as_slice());
        assert_eq!(rgb_out.as_slice(), lut.rgb_table().as_slice());
        assert_eq!(
            lut.nodata_palette(),
            &NodataPalette::from_rgb(lut.rgb_table()),
            "palette is built from the RGB view"
        );
    }

    #[test]
    fn nodata_palette_is_lazy_and_equality_ignores_init_state() {
        assert!(
            std::mem::size_of::<ColormapLut>() <= 1920,
            "ColormapLut should stay ~1.8 KiB without inline NodataPalette, got {}",
            std::mem::size_of::<ColormapLut>()
        );
        let table: [[u8; 3]; 256] = std::array::from_fn(|i| [i as u8, 255 - i as u8, 42]);
        let a = ColormapLut::from_rgb(&table);
        let b = a.clone();
        // Touch lazy caches on `a` only; `a == b` must still hold.
        let _ = a.nodata_palette();
        let _ = a.rgba_table();
        assert_eq!(a, b);
    }
}
