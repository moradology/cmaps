//! The embedded 211-entry colormap table exported from `rio-tiler` (internal).

use crate::lut::ColormapLut;
use std::sync::OnceLock;

/// Number of catalog colormaps (every [`crate::ColormapName`] but `Grayscale`).
const CATALOG_LEN: usize = 211;

// 211 x 256 RGBA8 colormaps derived from `rio-tiler` 9.4.14 (BSD-3-Clause; upstream sources
// include Matplotlib, cmocean, ColorBrewer, and rio-tiler custom colormaps). See `PROVENANCE.md`.
/// Planar, byte-delta encoded 211×256×4 RGBA colormap table (216,064 B), in catalog name order.
/// Plane order per colormap is R, G, B, A; each plane stores wrapping deltas between
/// consecutive entries.
const COLORMAPS_PLANAR: &[u8; CATALOG_LEN * 256 * 4] = include_bytes!("colormaps_all.bin");

/// Every catalog LUT in catalog name order, decoded once on first use.
pub(crate) fn catalog_luts() -> &'static [ColormapLut; CATALOG_LEN] {
    static ALL: OnceLock<Box<[ColormapLut; CATALOG_LEN]>> = OnceLock::new();
    ALL.get_or_init(|| {
        let planar = COLORMAPS_PLANAR;
        let luts: Vec<ColormapLut> = (0..CATALOG_LEN)
            .map(|c| {
                let base = c * 1024;
                let mut table = [[0u8; 4]; 256];
                let mut px = [0u8; 4];
                for (i, entry) in table.iter_mut().enumerate() {
                    for (k, channel) in px.iter_mut().enumerate() {
                        *channel = channel.wrapping_add(planar[base + k * 256 + i]);
                    }
                    *entry = px;
                }
                ColormapLut::from_rgba(&table)
            })
            .collect();
        luts.into_boxed_slice()
            .try_into()
            .unwrap_or_else(|_| unreachable!("decoded exactly CATALOG_LEN colormaps"))
    })
}

#[cfg(test)]
mod tests;
