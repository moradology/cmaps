//! Error types returned by parsers in this crate.

use std::fmt;

/// Broad category of a [`ParseColormapError`], for callers that want to react to a specific
/// failure (for example returning HTTP 413 for oversized input) without matching on messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ParseColormapErrorKind {
    /// Malformed input: unknown name, invalid JSON, bad key, color, or bound.
    Invalid,
    /// The custom colormap JSON text exceeds [`crate::CustomColormap::MAX_JSON_BYTES`].
    TooLarge,
    /// The custom colormap has more than [`crate::CustomColormap::MAX_ENTRIES`] entries.
    TooManyEntries,
}

/// Failure parsing a colormap name, colormap space, or custom JSON colormap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseColormapError {
    kind: ParseColormapErrorKind,
    message: String,
}

impl ParseColormapError {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self::with_kind(ParseColormapErrorKind::Invalid, message)
    }

    pub(crate) fn with_kind(kind: ParseColormapErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    /// Human-readable description of what was wrong with the input.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// The category of this error.
    pub fn kind(&self) -> ParseColormapErrorKind {
        self.kind
    }
}

impl fmt::Display for ParseColormapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ParseColormapError {}

/// Failure parsing a `rio-color` style color formula string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorFormulaError {
    message: String,
}

impl ColorFormulaError {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    /// Human-readable description of what was wrong with the input.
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
