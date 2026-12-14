//! The embedded 211-entry colormap table exported from `rio-tiler` (internal).

use crate::lut::ColormapLut;
use std::sync::OnceLock;

/// Number of catalog colormaps (every [`crate::ColormapName`] but `Grayscale`).
const CATALOG_LEN: usize = 211;

// 211 x 256 RGBA8 colormaps derived from `rio-tiler` 9.4.14 (BSD-3-Clause). Upstream sources
// keep their own terms: Matplotlib (PSF-2.0, plus Apache-2.0 / BSD-3-Clause / MIT / Yorick for
// bundled palettes), cmocean (MIT), ColorBrewer (Apache-2.0), and the `cfastie` / `schwarzwald`
// tables (CC-BY-SA-3.0). See `PROVENANCE.md` and `NOTICE`.
/// Planar, byte-delta encoded 211×256×4 RGBA colormap table (216,064 B), in catalog name order.
/// Plane order per colormap is R, G, B, A; each plane stores wrapping deltas between
/// consecutive entries.
const COLORMAPS_PLANAR: &[u8; CATALOG_LEN * 256 * 4] = include_bytes!("colormaps_all.bin");

/// Decode a single catalog LUT from the planar byte-delta table.
fn decode_lut(index: usize) -> ColormapLut {
    let planar = COLORMAPS_PLANAR;
    let base = index * 1024;
    let mut table = [[0u8; 4]; 256];
    let mut px = [0u8; 4];
    for (i, entry) in table.iter_mut().enumerate() {
        for (k, channel) in px.iter_mut().enumerate() {
            *channel = channel.wrapping_add(planar[base + k * 256 + i]);
        }
        *entry = px;
    }
    ColormapLut::from_rgba(&table)
}

/// One lazily initialized LUT per catalog entry (~3.4 KiB static), so looking up a single
/// colormap decodes and allocates only that entry rather than all 211.
static SLOTS: [OnceLock<Box<ColormapLut>>; CATALOG_LEN] = [const { OnceLock::new() }; CATALOG_LEN];

/// Return catalog LUT `index`, decoding it on first use.
#[inline]
pub(crate) fn catalog_lut(index: usize) -> &'static ColormapLut {
    SLOTS[index].get_or_init(|| Box::new(decode_lut(index)))
}

#[cfg(test)]
mod tests;
