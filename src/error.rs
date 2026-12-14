//! Error types returned by the constructors and parsers in this crate.
//!
//! Both follow the `std::io::Error` shape: a `#[non_exhaustive]` kind to match on plus a
//! human-readable message for logs and HTTP responses.

use std::fmt;

/// Broad category of a [`ColormapError`], for callers that want to react to a specific
/// failure (for example HTTP 413 for oversized input) without matching on messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ColormapErrorKind {
    /// Not a known colormap name (or colormap space name).
    UnknownName,
    /// Custom colormap text is not JSON, or is JSON of the wrong shape (neither an object nor
    /// an array).
    InvalidJson,
    /// A key, stop, bound or colour is malformed (non-integer discrete key, non-finite stop,
    /// NaN bound, empty or reversed interval, colour that is not `[r, g, b(, a)]` / `#rgb(a)` / `#rrggbb(aa)`).
    InvalidEntry,
    /// The colormap has no entries. TiTiler treats `{}` / `[]` as "no colormap"; callers that
    /// want that can match on this kind.
    Empty,
    /// The custom colormap JSON text exceeds `CustomColormap::MAX_JSON_BYTES`.
    TooLarge,
    /// The colormap has more than [`crate::CustomColormap::MAX_ENTRIES`] entries.
    TooManyEntries,
}

/// Failure building or parsing a colormap, colormap name, or colormap space.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColormapError {
    kind: ColormapErrorKind,
    message: String,
}

impl ColormapError {
    pub(crate) fn new(kind: ColormapErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    /// The category of this error.
    #[inline]
    pub fn kind(&self) -> ColormapErrorKind {
        self.kind
    }

    /// Human-readable description of what was wrong with the input.
    #[inline]
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for ColormapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ColormapError {}

/// Broad category of a [`ColorFormulaError`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ColorFormulaErrorKind {
    /// The formula text is longer than [`crate::ColorFormula::MAX_LEN`] bytes.
    TooLong,
    /// The formula compiles to more than [`crate::ColorFormula::MAX_STAGES`] stages.
    TooManyStages,
    /// An operation other than `Gamma`, `Sigmoidal` or `Saturation`.
    UnknownOp,
    /// A missing, unparseable or out-of-range argument or channel specifier.
    BadArgument,
}

/// Failure parsing a `rio-color` style color formula string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorFormulaError {
    kind: ColorFormulaErrorKind,
    message: String,
}

impl ColorFormulaError {
    pub(crate) fn new(kind: ColorFormulaErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    /// The category of this error.
    #[inline]
    pub fn kind(&self) -> ColorFormulaErrorKind {
        self.kind
    }

    /// Human-readable description of what was wrong with the input.
    #[inline]
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for ColorFormulaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ColorFormulaError {}
