//! Colormaps, zero-allocation 256-entry LUTs, and `rio-color` style color formulas.
//!
//! * [`ColormapName`] — 211 built-in named colormaps (matplotlib, cmocean, ColorBrewer and
//!   rio-tiler custom ramps) resolved to a static [`ColormapLut`] with no per-call allocation.
//! * [`CustomColormap`] — TiTiler-style JSON colormaps (discrete, linear, interval).
//! * [`ColorFormula`] — `Gamma`, `Sigmoidal` and `Saturation` operations compiled into LUTs.
//!
//! ```
//! # #[cfg(feature = "catalog")] {
//! use cmaps::{ColormapName, ColorFormula};
//!
//! let lut = "viridis".parse::<ColormapName>().unwrap().lut();
//! let [r, g, b] = lut.rgb[128];
//! assert_eq!([r, g, b], lut.rgba_u32[128].to_le_bytes()[..3]);
//!
//! let f = ColorFormula::parse("Gamma RGB 1.5 Sigmoidal RGB 10 0.35").unwrap();
//! let (r, g, b) = f.apply_rgb(r, g, b);
//! # let _ = (r, g, b);
//! # }
//! ```
//!
//! # Cargo features
//!
//! * `catalog` (default) — the 211 built-in colormaps ([`ColormapName`], [`catalog_lut`], …).
//!   Disable it to drop the ~216 KB embedded table, e.g. for size-sensitive WASM builds.
//! * `json` (default) — TiTiler JSON colormap parsing via `serde_json`
//!   ([`CustomColormap::parse_opt`], [`ColormapLut::from_json_str`], …).
//!
//! See `PROVENANCE.md` for the licenses of the embedded palette data.

#![forbid(unsafe_code)]
#![warn(missing_docs, missing_debug_implementations, unreachable_pub)]
#![cfg_attr(docsrs, feature(doc_cfg))]

mod color_formula;
mod colormap;
#[cfg(feature = "catalog")]
mod colormap_catalog;
mod error;
mod lut;
pub mod oklab;
mod srgb;

pub use color_formula::{ColorFormula, LutThenSaturation, RgbLutRefs};
#[cfg(feature = "catalog")]
#[cfg_attr(docsrs, doc(cfg(feature = "catalog")))]
pub use colormap::ColormapName;
pub use colormap::{ColormapLut, ColormapSpace, CustomColormap, build_nodata_plte};
#[cfg(feature = "catalog")]
#[cfg_attr(docsrs, doc(cfg(feature = "catalog")))]
pub use colormap_catalog::{
    COLORMAP_CATALOG_NAMES, catalog_lut, lookup_catalog_index, lookup_catalog_index_const,
    try_catalog_lut,
};
pub use error::{ColorFormulaError, ParseColormapError, ParseColormapErrorKind};
pub use lut::nodata_index;
