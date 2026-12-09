//! The 211-entry built-in colormap catalog exported from `rio-tiler`.

use crate::lut::ColormapLut;
use std::sync::OnceLock;

// 211 x 256 RGBA8 colormaps derived from `rio-tiler` 9.4.14 (BSD-3-Clause; upstream sources
// include Matplotlib, cmocean, ColorBrewer, and rio-tiler custom colormaps). See `PROVENANCE.md`.
/// Planar, byte-delta encoded 211×256×4 RGBA colormap table (216,064 B). Plane order per
/// colormap is R, G, B, A; each plane stores wrapping deltas between consecutive entries.
const COLORMAPS_PLANAR: &[u8; 211 * 256 * 4] = include_bytes!("colormaps_all.bin");

/// Sorted lowercase names of the 211 catalog colormaps; a name's position is its catalog index.
pub const COLORMAP_CATALOG_NAMES: &[&str; 211] = &[
    "accent",
    "accent_r",
    "afmhot",
    "afmhot_r",
    "algae",
    "algae_r",
    "amp",
    "amp_r",
    "autumn",
    "autumn_r",
    "balance",
    "balance_r",
    "binary",
    "binary_r",
    "blues",
    "blues_r",
    "bone",
    "bone_r",
    "brbg",
    "brbg_r",
    "brg",
    "brg_r",
    "bugn",
    "bugn_r",
    "bupu",
    "bupu_r",
    "bwr",
    "bwr_r",
    "cfastie",
    "cividis",
    "cividis_r",
    "cmrmap",
    "cmrmap_r",
    "cool",
    "cool_r",
    "coolwarm",
    "coolwarm_r",
    "copper",
    "copper_r",
    "cubehelix",
    "cubehelix_r",
    "curl",
    "curl_r",
    "dark2",
    "dark2_r",
    "deep",
    "deep_r",
    "delta",
    "delta_r",
    "dense",
    "dense_r",
    "diff",
    "diff_r",
    "flag",
    "flag_r",
    "gist_earth",
    "gist_earth_r",
    "gist_gray",
    "gist_gray_r",
    "gist_heat",
    "gist_heat_r",
    "gist_ncar",
    "gist_ncar_r",
    "gist_rainbow",
    "gist_rainbow_r",
    "gist_stern",
    "gist_stern_r",
    "gist_yarg",
    "gist_yarg_r",
    "gnbu",
    "gnbu_r",
    "gnuplot",
    "gnuplot2",
    "gnuplot2_r",
    "gnuplot_r",
    "gray",
    "gray_r",
    "greens",
    "greens_r",
    "greys",
    "greys_r",
    "haline",
    "haline_r",
    "hot",
    "hot_r",
    "hsv",
    "hsv_r",
    "ice",
    "ice_r",
    "inferno",
    "inferno_r",
    "jet",
    "jet_r",
    "magma",
    "magma_r",
    "matter",
    "matter_r",
    "nipy_spectral",
    "nipy_spectral_r",
    "ocean",
    "ocean_r",
    "oranges",
    "oranges_r",
    "orrd",
    "orrd_r",
    "oxy",
    "oxy_r",
    "paired",
    "paired_r",
    "pastel1",
    "pastel1_r",
    "pastel2",
    "pastel2_r",
    "phase",
    "phase_r",
    "pink",
    "pink_r",
    "piyg",
    "piyg_r",
    "plasma",
    "plasma_r",
    "prgn",
    "prgn_r",
    "prism",
    "prism_r",
    "pubu",
    "pubu_r",
    "pubugn",
    "pubugn_r",
    "puor",
    "puor_r",
    "purd",
    "purd_r",
    "purples",
    "purples_r",
    "rain",
    "rain_r",
    "rainbow",
    "rainbow_r",
    "rdbu",
    "rdbu_r",
    "rdgy",
    "rdgy_r",
    "rdpu",
    "rdpu_r",
    "rdylbu",
    "rdylbu_r",
    "rdylgn",
    "rdylgn_r",
    "reds",
    "reds_r",
    "rplumbo",
    "schwarzwald",
    "seismic",
    "seismic_r",
    "set1",
    "set1_r",
    "set2",
    "set2_r",
    "set3",
    "set3_r",
    "solar",
    "solar_r",
    "spectral",
    "spectral_r",
    "speed",
    "speed_r",
    "spring",
    "spring_r",
    "summer",
    "summer_r",
    "tab10",
    "tab10_r",
    "tab20",
    "tab20_r",
    "tab20b",
    "tab20b_r",
    "tab20c",
    "tab20c_r",
    "tarn",
    "tarn_r",
    "tempo",
    "tempo_r",
    "terrain",
    "terrain_r",
    "thermal",
    "thermal_r",
    "topo",
    "topo_r",
    "turbid",
    "turbid_r",
    "turbo",
    "turbo_r",
    "twilight",
    "twilight_r",
    "twilight_shifted",
    "twilight_shifted_r",
    "viridis",
    "viridis_r",
    "winter",
    "winter_r",
    "wistia",
    "wistia_r",
    "ylgn",
    "ylgn_r",
    "ylgnbu",
    "ylgnbu_r",
    "ylorbr",
    "ylorbr_r",
    "ylorrd",
    "ylorrd_r",
];

/// Binary-search a canonical lowercase name in [`COLORMAP_CATALOG_NAMES`], returning its index.
pub fn lookup_catalog_index(lower_name: &str) -> Option<u16> {
    COLORMAP_CATALOG_NAMES
        .binary_search(&lower_name)
        .ok()
        .map(|i| i as u16)
}

/// Compile-time lookup of a canonical lowercase name in `COLORMAP_CATALOG_NAMES`.
/// Panics at compile time if the name is absent from the catalog.
pub const fn lookup_catalog_index_const(lower_name: &str) -> u16 {
    let target = lower_name.as_bytes();
    let mut i = 0;
    while i < COLORMAP_CATALOG_NAMES.len() {
        let cand = COLORMAP_CATALOG_NAMES[i].as_bytes();
        if cand.len() == target.len() {
            let mut j = 0;
            let mut eq = true;
            while j < cand.len() {
                if cand[j] != target[j] {
                    eq = false;
                    break;
                }
                j += 1;
            }
            if eq {
                return i as u16;
            }
        }
        i += 1;
    }
    panic!("colormap name missing from COLORMAP_CATALOG_NAMES")
}

fn all_catalog_luts() -> &'static [ColormapLut] {
    static ALL: OnceLock<Box<[ColormapLut]>> = OnceLock::new();
    ALL.get_or_init(|| {
        let count = COLORMAP_CATALOG_NAMES.len();
        let planar = COLORMAPS_PLANAR;

        let mut v = Vec::with_capacity(count);
        for c in 0..count {
            let base = c * 1024;
            let mut rgba_u32 = [0u32; 256];
            let mut rgb = [[0u8; 3]; 256];
            let (mut r, mut g, mut b, mut a) = (0u8, 0u8, 0u8, 0u8);
            for i in 0..256 {
                r = r.wrapping_add(planar[base + i]);
                g = g.wrapping_add(planar[base + 256 + i]);
                b = b.wrapping_add(planar[base + 512 + i]);
                a = a.wrapping_add(planar[base + 768 + i]);
                rgb[i] = [r, g, b];
                rgba_u32[i] = u32::from_le_bytes([r, g, b, a]);
            }
            v.push(ColormapLut::new(rgba_u32, rgb));
        }
        v.into_boxed_slice()
    })
}

/// Fallible lookup into the built-in colormap catalog by index.
///
/// Returns `None` when `idx` is out of range (`idx as usize >= COLORMAP_CATALOG_NAMES.len()`)
/// instead of silently clamping to the last colormap.
pub fn try_catalog_lut(idx: u16) -> Option<&'static ColormapLut> {
    all_catalog_luts().get(idx as usize)
}

/// Look up a built-in colormap catalog LUT by index, clamping out-of-range indices
/// to the last catalog entry for backwards compatibility.
///
/// Prefer [`try_catalog_lut`] when validating untrusted or dynamically constructed
/// [`crate::ColormapName::Catalog`] indices.
pub fn catalog_lut(idx: u16) -> &'static ColormapLut {
    let luts = all_catalog_luts();
    &luts[(idx as usize).min(luts.len() - 1)]
}

#[cfg(test)]
mod tests;
