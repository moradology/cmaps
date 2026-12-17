//! [`ColormapName`]: the identity grayscale ramp plus the 211 `rio-tiler` catalog colormaps.

use crate::error::{ColormapError, ColormapErrorKind};
use crate::lut::ColormapLut;
use std::sync::OnceLock;

/// Defines [`ColormapName`], its `ALL` table, and the sorted catalog name table from one list.
///
/// Generated rows select a family blob, an RGB base, and optional reverse corrections.
macro_rules! catalog {
    ($(
        $variant:ident => $name:literal, $feature:literal, $blob:ident, $slot:ident,
        $base:literal, $reverse:literal, $start:literal, $end:literal;
    )*) => {
        /// A built-in colormap: the identity grayscale ramp or one of the enabled `rio-tiler`
        /// catalog colormaps (matplotlib, cmocean, ColorBrewer and rio-tiler's own ramps,
        /// each with its `_r` reversed variant where upstream has one).
        ///
        /// Parse with [`str::parse`] (trims whitespace,
        /// case-insensitive, accepts `grey` and `ndvi` when their targets are enabled), then
        /// call [`ColormapName::lut`]. Every variant round-trips:
        /// `name.as_str().parse() == Ok(name)`.
        ///
        /// Ordering matches [`ColormapName::ALL`]: [`ColormapName::Grayscale`] first, followed
        /// by [`ColormapName::CATALOG`] in sorted canonical name order.
        ///
        /// ```
        /// # #[cfg(feature = "catalog")] {
        /// use cmaps::ColormapName;
        ///
        /// let name: ColormapName = " Viridis ".parse().unwrap();
        /// assert_eq!(name, ColormapName::Viridis);
        /// assert_eq!("viridis".parse::<ColormapName>(), Ok(ColormapName::Viridis));
        /// assert_eq!(name.as_str(), "viridis");
        /// assert_eq!("grayscale".parse(), Ok(ColormapName::Grayscale));
        /// assert_eq!("ndvi".parse(), Ok(ColormapName::Rdylgn));
        /// assert_eq!(ColormapName::Grey, ColormapName::Gray);
        /// # }
        /// ```
        #[non_exhaustive]
        #[repr(u8)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum ColormapName {
            /// `grayscale`: the identity `0..=255` ramp, used to draw a single band without a
            /// colormap. Distinct from matplotlib's `ColormapName::Gray`, which differs by 1
            /// in 24 entries.
            Grayscale,
            $(
                #[cfg(feature = $feature)]
                #[doc = concat!("`", $name, "`")]
                $variant,
            )*
        }

        /// Sorted canonical names of the catalog colormaps; entry `i` is variant `i + 1`.
        const CATALOG_NAMES: &[&str] = &[$(#[cfg(feature = $feature)] $name,)*];

        pub(crate) static TABLES: &[crate::colormap_catalog::Table] = &[$(
            #[cfg(feature = $feature)]
            crate::colormap_catalog::Table {
                data: $blob,
                slot: ColormapName::$slot as u8 - 1,
                base: $base,
                reverse: $reverse,
                start: $start,
                end: $end,
            },
        )*];

        impl ColormapName {
            /// The enabled `rio-tiler` catalog colormaps in sorted canonical name order (every
            /// variant except [`ColormapName::Grayscale`]).
            pub const CATALOG: &'static [Self] = &[$(#[cfg(feature = $feature)] Self::$variant,)*];

            /// Every colormap, [`ColormapName::Grayscale`] first and then [`Self::CATALOG`]
            /// (212 entries with `catalog`).
            pub const ALL: &'static [Self] = &[Self::Grayscale, $(#[cfg(feature = $feature)] Self::$variant,)*];
        }
    };
}

include!("colormap_catalog/names.rs");

const MAX_NAME_LEN: usize = "twilight_shifted_r".len();

/// Spellings that are not catalog names but alias a catalog colormap.
const ALIASES: &[(&str, ColormapName)] = &[
    #[cfg(feature = "core")]
    ("grey", ColormapName::Gray),
    #[cfg(feature = "colorbrewer")]
    ("ndvi", ColormapName::Rdylgn),
];

/// The identity `0..=255` grayscale table.
const fn identity_grayscale_rgb() -> [[u8; 3]; 256] {
    let mut table = [[0u8; 3]; 256];
    let mut i = 0usize;
    while i < 256 {
        let v = i as u8;
        table[i] = [v, v, v];
        i += 1;
    }
    table
}

impl ColormapName {
    /// Alias of [`ColormapName::Gray`] (British spelling `grey`).
    #[allow(non_upper_case_globals)]
    #[cfg(feature = "core")]
    pub const Grey: Self = Self::Gray;

    /// Alias of [`ColormapName::Rdylgn`] (TiTiler's `ndvi` spelling).
    #[allow(non_upper_case_globals)]
    #[cfg(feature = "colorbrewer")]
    pub const Ndvi: Self = Self::Rdylgn;

    /// Canonical lowercase name (`"grayscale"` for [`ColormapName::Grayscale`]).
    #[inline]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Grayscale => "grayscale",
            other => CATALOG_NAMES[other as usize - 1],
        }
    }

    /// The static 256-entry LUT for this colormap (decoded lazily on first use, never reallocated).
    #[inline]
    pub fn lut(self) -> &'static ColormapLut {
        match self {
            Self::Grayscale => {
                static LUT: OnceLock<ColormapLut> = OnceLock::new();
                LUT.get_or_init(|| ColormapLut::from_rgb(&identity_grayscale_rgb()))
            }
            other => crate::colormap_catalog::catalog_lut(other as usize - 1),
        }
    }

    /// Borrow 256 RGBA8 entries without heap allocation. The first lookup
    /// decodes into static storage, independently of the CPU [`Self::lut`] cache.
    pub fn static_rgba_table(self) -> &'static [[u8; 4]; 256] {
        match self {
            Self::Grayscale => {
                static TABLE: OnceLock<[[u8; 4]; 256]> = OnceLock::new();
                TABLE.get_or_init(|| identity_grayscale_rgb().map(|[r, g, b]| [r, g, b, 255]))
            }
            other => crate::colormap_catalog::catalog_rgba(other as usize - 1),
        }
    }

    /// The same storage as [`Self::static_rgba_table`], in RGBA byte order.
    #[inline]
    pub fn static_rgba_bytes(self) -> &'static [u8; 1024] {
        self.static_rgba_table()
            .as_flattened()
            .try_into()
            .expect("256 RGBA8 entries")
    }

    /// Borrow a static RGBA8 table by name or alias, ignoring case and
    /// surrounding whitespace. Unknown names return `None` without allocating.
    pub fn static_rgba_by_name(name: &str) -> Option<&'static [[u8; 4]; 256]> {
        Self::lookup(name.trim()).map(Self::static_rgba_table)
    }

    /// Case-insensitive lookup of an already-trimmed name or alias.
    fn lookup(name: &str) -> Option<Self> {
        let mut buf = [0; MAX_NAME_LEN];
        let bytes = buf.get_mut(..name.len())?;
        bytes.copy_from_slice(name.as_bytes());
        bytes.make_ascii_lowercase();
        let lower = std::str::from_utf8(bytes).ok()?;
        if lower == "grayscale" {
            return Some(Self::Grayscale);
        }
        if let Some(&(_, alias)) = ALIASES.iter().find(|(spelling, _)| *spelling == lower) {
            return Some(alias);
        }
        CATALOG_NAMES
            .binary_search(&lower)
            .ok()
            .map(|i| Self::CATALOG[i])
    }
}

impl AsRef<str> for ColormapName {
    #[inline]
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl std::fmt::Display for ColormapName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for ColormapName {
    type Err = ColormapError;

    /// Parse a colormap name: surrounding whitespace is trimmed, case is ignored, and the
    /// aliases `grey` and `ndvi` are accepted when their targets are enabled. Unknown names are
    /// [`ColormapErrorKind::UnknownName`].
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let trimmed = s.trim();
        Self::lookup(trimmed).ok_or_else(|| {
            let shown: String = trimmed.chars().take(64).collect();
            ColormapError::new(
                ColormapErrorKind::UnknownName,
                format!(
                    "unknown colormap '{shown}' (expected a rio-tiler colormap name such as \
                     viridis, magma, plasma, inferno, turbo, terrain, coolwarm, rdylgn)"
                ),
            )
        })
    }
}

#[cfg(test)]
mod tests;
