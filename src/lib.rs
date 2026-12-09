//! Colormaps, zero-allocation 256-entry LUTs, and `rio-color` style color formulas.
//!
//! * [`ColormapName`] — 211 built-in named colormaps (matplotlib, cmocean, ColorBrewer and
//!   rio-tiler custom ramps) resolved to a static [`ColormapLut`] with no per-call allocation.
//! * [`CustomColormap`] — TiTiler-style JSON colormaps (discrete, linear, interval).
//! * [`ColorFormula`] — `Gamma`, `Sigmoidal` and `Saturation` operations compiled into LUTs.
//!
//! ```
//! use cmaps::{ColormapName, ColorFormula};
//!
//! let lut = "viridis".parse::<ColormapName>().unwrap().lut();
//! let [r, g, b] = lut.rgb[128];
//! assert_eq!([r, g, b], lut.rgba_u32[128].to_le_bytes()[..3]);
//!
//! let f = ColorFormula::parse("Gamma RGB 1.5 Sigmoidal RGB 10 0.35").unwrap();
//! let (r, g, b) = f.apply_rgb(r, g, b);
//! # let _ = (r, g, b);
//! ```
//!
//! See `PROVENANCE.md` for the licenses of the embedded palette data.

#![forbid(unsafe_code)]
#![warn(unreachable_pub)]

mod color_formula;
mod colormap;
mod colormap_catalog;
mod error;
pub mod oklab;

pub use color_formula::{ColorFormula, LutThenSaturation, RgbLutRefs};
pub use colormap::{ColormapLut, ColormapName, ColormapSpace, CustomColormap, build_nodata_plte};
pub use colormap_catalog::{
    COLORMAP_CATALOG_NAMES, catalog_lut, lookup_catalog_index, lookup_catalog_index_const,
    nodata_index, try_catalog_lut,
};
pub use error::{ColorFormulaError, ParseColormapError, ParseColormapErrorKind};
