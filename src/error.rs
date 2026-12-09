//! Error types returned by parsers in this crate.

use std::fmt;

macro_rules! message_error {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct $name {
            message: String,
        }

        impl $name {
            pub(crate) fn new(message: impl Into<String>) -> Self {
                Self { message: message.into() }
            }

            /// Human-readable description of what was wrong with the input.
            pub fn message(&self) -> &str {
                &self.message
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.message)
            }
        }

        impl std::error::Error for $name {}
    };
}

message_error!(
    /// Failure parsing a colormap name, colormap space, or custom JSON colormap.
    ParseColormapError
);

message_error!(
    /// Failure parsing a `rio-color` style color formula string.
    ColorFormulaError
);
