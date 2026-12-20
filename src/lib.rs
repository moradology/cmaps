//! Colormaps, lazily cached 256-entry LUTs with allocation-free pixel lookup, and
//! `rio-color` style color formulas.
//!
//! * `ColormapName` (`catalog` feature) — 211 built-in named colormaps (matplotlib, cmocean,
//!   ColorBrewer and rio-tiler custom ramps) plus the identity `Grayscale` ramp.
//!   `ColormapName::lut()` allocates and caches each catalog LUT on first use.
//!   `Grayscale` uses static storage.
//! * [`ColormapLut`] — [`ColormapLut::rgba_table`] and [`ColormapLut::nodata_palette`] each
//!   allocate and cache their result on first use. Pixel lookups via [`ColormapLut::rgba_at`]
//!   and [`ColormapLut::rgb_at`] never allocate.
//! * [`CustomColormap`] — discrete, linear and interval colormaps, built in code or (with the
//!   `json` feature) from TiTiler-style JSON. [`Rescale`] maps values into `0..=255`, and
//!   its [`Rounding`] picks the nearest byte or TiTiler's truncating `uint8` cast.
//! * [`ColorFormula`] — `Gamma`, `Sigmoidal` and `Saturation` operations compiled into LUTs.
//! * [`Colormap2dName`] — four bivariate presets backed by 256 × 256 [`Lut2d`] tables.
//! * [`oklab`] — OKLab conversion, blending and relighting.
//!
//! ```
//! # #[cfg(feature = "catalog")] {
//! use cmaps::{ColorFormula, ColormapName};
//!
//! let lut = "viridis".parse::<ColormapName>().unwrap().lut();
//! let rgb = lut.rgb_at(128);
//! assert_eq!(rgb, lut.rgba_at(128)[..3]);
//!
//! let f = "Gamma RGB 1.5 Sigmoidal RGB 10 0.35".parse::<ColorFormula>().unwrap();
//! let graded = f.apply(rgb);
//! # let _ = graded;
//! # }
//! ```
//!
//! # Streaming and GPU rendering
//!
//! With the default `catalog` feature, borrow the palette once before processing a tile.
//! The first access decodes the requested ramp into static storage without heap allocation.
//! Both views share those bytes. This cache is independent of `ColormapName::lut()`,
//! so using both paths can decode a ramp twice.
//!
//! ```
//! # #[cfg(feature = "catalog")] {
//! use cmaps::ColormapName;
//!
//! let table: &'static [[u8; 4]; 256] = ColormapName::static_rgba_by_name("viridis").unwrap();
//! let bytes: &'static [u8; 1024] = ColormapName::Viridis.static_rgba_bytes();
//! let index = 128_u8;
//! assert_eq!(table[usize::from(index)], bytes[512..516]);
//! # }
//! ```
//!
//! For a fused SIMD pipeline, hoist `name.static_rgba_table()` outside the loop and
//! index it with each rescaled byte. For WebGL, upload `bytes` as a 256 × 1 RGBA8
//! texture with nearest filtering to emulate a 1D lookup. The Rust view needs no
//! staging copy. The graphics API may still copy during upload.
//!
//! The engine handles rescaling, nodata and pixel output in its kernel or shader.
//! Skip the CPU `apply_*` methods when the engine already performs those steps.
//!
//! # `ColormapName::Grayscale` vs `ColormapName::Gray`
//!
//! With the full catalog enabled:
//!
//! * `"grayscale"` parses to `ColormapName::Grayscale`, the exact `0..=255` identity ramp
//!   (`[i, i, i, 255]`). It is included in `ColormapName::ALL` (212 entries) and omitted from
//!   `ColormapName::CATALOG` (the 211 `rio-tiler` ramps).
//! * `"gray"` and `"grey"` parse to `ColormapName::Gray` (also aliased as `ColormapName::Grey`),
//!   which is matplotlib's `gray` ramp from `rio-tiler` and differs from the identity by 1 LSB in
//!   24 entries (for example, index 33 is `[32, 32, 32]`).
//!
//! # Cargo features
//!
//! * `catalog` (default) enables all 211 exported ramps (82,018 bytes of palette data).
//!   Disable defaults and select `core`, `colorbrewer`, `matplotlib` (includes both),
//!   `cmocean`, `scientific` (core and cmocean), or `rio` for a smaller catalog.
//!   Any palette feature enables `ColormapName` with the selected ramps and `Grayscale`.
//!   Numeric discriminants depend on the enabled set. Persist canonical names instead.
//! * `json` — TiTiler JSON colormap parsing via `serde_json` (`CustomColormap::from_json`,
//!   `CustomColormap::from_json_value`, `JsonKind`).
//!
//! The crate's code is MIT-licensed. The `catalog` palette data is third-party (Matplotlib,
//! ColorBrewer, cmocean, rio-tiler and others), including two CC-BY-SA-3.0 tables (`cfastie`,
//! `schwarzwald`); see `PROVENANCE.md` and `NOTICE`. Only `rio` embeds these two tables.

#![forbid(unsafe_code)]
#![warn(missing_docs, missing_debug_implementations, unreachable_pub)]
#![cfg_attr(docsrs, feature(doc_cfg))]

mod bivariate;
mod color_formula;
mod colormap;
#[cfg(any(
    feature = "core",
    feature = "colorbrewer",
    feature = "cmocean",
    feature = "rio"
))]
mod colormap_catalog;
mod error;
mod lut;
#[cfg(any(
    feature = "core",
    feature = "colorbrewer",
    feature = "cmocean",
    feature = "rio"
))]
mod name;
pub mod oklab;
mod srgb;

pub use bivariate::{Colormap2dName, Lut2d};
pub use color_formula::{Channels, ColorFormula, SinglePass, Transparent};
#[cfg(feature = "json")]
#[cfg_attr(docsrs, doc(cfg(feature = "json")))]
pub use colormap::JsonKind;
pub use colormap::{
    ColormapSpace, ColormapView, CustomColormap, DiscreteSparse, DiscreteSparseIter, Rescale,
    Rounding,
};
pub use error::{ColorFormulaError, ColorFormulaErrorKind, ColormapError, ColormapErrorKind};
pub use lut::{ColormapLut, NodataPalette};
#[cfg(any(
    feature = "core",
    feature = "colorbrewer",
    feature = "cmocean",
    feature = "rio"
))]
pub use name::ColormapName;

/// The README example, compiled and run as a doctest.
#[cfg(all(doctest, feature = "catalog"))]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
