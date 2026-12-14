//! [`ColormapName`]: the identity grayscale ramp plus the 211 `rio-tiler` catalog colormaps.

use crate::error::{ColormapError, ColormapErrorKind};
use crate::lut::ColormapLut;
use std::sync::OnceLock;

/// Defines [`ColormapName`], its `ALL` table, and the sorted catalog name table from one list.
///
/// Each row is `Variant => "canonical_name"`; the variant is the name in UpperCamelCase,
/// split on `_`. Rows must stay sorted by name (catalog order is the order of the planar data
/// in `colormaps_all.bin`, and `FromStr` binary-searches it). `scripts/gen_colormaps.py` reads
/// the names from this list.
macro_rules! catalog {
    ($($variant:ident => $name:literal,)*) => {
        /// A built-in colormap: the identity grayscale ramp or one of the 211 `rio-tiler`
        /// catalog colormaps (matplotlib, cmocean, ColorBrewer and rio-tiler's own ramps,
        /// each with its `_r` reversed variant where upstream has one).
        ///
        /// Parse with [`str::parse`] or [`ColormapName::parse`] (trims whitespace,
        /// case-insensitive, accepts the aliases `grey` = `gray` and `ndvi` = `rdylgn`), then
        /// call [`ColormapName::lut`]. Every variant round-trips:
        /// `name.as_str().parse() == Ok(name)`.
        ///
        /// Ordering matches [`ColormapName::ALL`]: [`ColormapName::Grayscale`] first, followed
        /// by [`ColormapName::CATALOG`] in sorted canonical name order.
        ///
        /// ```
        /// use cmaps::ColormapName;
        ///
        /// let name: ColormapName = " Viridis ".parse().unwrap();
        /// assert_eq!(name, ColormapName::Viridis);
        /// assert_eq!(ColormapName::parse("viridis"), Ok(ColormapName::Viridis));
        /// assert_eq!(name.as_str(), "viridis");
        /// assert_eq!("grayscale".parse(), Ok(ColormapName::Grayscale));
        /// assert_eq!("ndvi".parse(), Ok(ColormapName::Rdylgn));
        /// assert_eq!(ColormapName::Grey, ColormapName::Gray);
        /// ```
        #[non_exhaustive]
        #[repr(u8)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum ColormapName {
            /// `grayscale`: the identity `0..=255` ramp, used to draw a single band without a
            /// colormap. Distinct from matplotlib's [`ColormapName::Gray`], which differs by 1
            /// in 24 entries.
            Grayscale,
            $(
                #[doc = concat!("`", $name, "`")]
                $variant,
            )*
        }

        /// Sorted canonical names of the catalog colormaps; entry `i` is variant `i + 1`.
        const CATALOG_NAMES: &[&str] = &[$($name,)*];

        impl ColormapName {
            /// The 211 `rio-tiler` catalog colormaps in sorted canonical name order (every
            /// variant except [`ColormapName::Grayscale`]).
            pub const CATALOG: &'static [Self] = &[$(Self::$variant,)*];

            /// Every colormap, [`ColormapName::Grayscale`] first and then [`Self::CATALOG`]
            /// (212 entries).
            pub const ALL: &'static [Self] = &[Self::Grayscale, $(Self::$variant,)*];
        }
    };
}

catalog! {
    Accent => "accent",
    AccentR => "accent_r",
    Afmhot => "afmhot",
    AfmhotR => "afmhot_r",
    Algae => "algae",
    AlgaeR => "algae_r",
    Amp => "amp",
    AmpR => "amp_r",
    Autumn => "autumn",
    AutumnR => "autumn_r",
    Balance => "balance",
    BalanceR => "balance_r",
    Binary => "binary",
    BinaryR => "binary_r",
    Blues => "blues",
    BluesR => "blues_r",
    Bone => "bone",
    BoneR => "bone_r",
    Brbg => "brbg",
    BrbgR => "brbg_r",
    Brg => "brg",
    BrgR => "brg_r",
    Bugn => "bugn",
    BugnR => "bugn_r",
    Bupu => "bupu",
    BupuR => "bupu_r",
    Bwr => "bwr",
    BwrR => "bwr_r",
    Cfastie => "cfastie",
    Cividis => "cividis",
    CividisR => "cividis_r",
    Cmrmap => "cmrmap",
    CmrmapR => "cmrmap_r",
    Cool => "cool",
    CoolR => "cool_r",
    Coolwarm => "coolwarm",
    CoolwarmR => "coolwarm_r",
    Copper => "copper",
    CopperR => "copper_r",
    Cubehelix => "cubehelix",
    CubehelixR => "cubehelix_r",
    Curl => "curl",
    CurlR => "curl_r",
    Dark2 => "dark2",
    Dark2R => "dark2_r",
    Deep => "deep",
    DeepR => "deep_r",
    Delta => "delta",
    DeltaR => "delta_r",
    Dense => "dense",
    DenseR => "dense_r",
    Diff => "diff",
    DiffR => "diff_r",
    Flag => "flag",
    FlagR => "flag_r",
    GistEarth => "gist_earth",
    GistEarthR => "gist_earth_r",
    GistGray => "gist_gray",
    GistGrayR => "gist_gray_r",
    GistHeat => "gist_heat",
    GistHeatR => "gist_heat_r",
    GistNcar => "gist_ncar",
    GistNcarR => "gist_ncar_r",
    GistRainbow => "gist_rainbow",
    GistRainbowR => "gist_rainbow_r",
    GistStern => "gist_stern",
    GistSternR => "gist_stern_r",
    GistYarg => "gist_yarg",
    GistYargR => "gist_yarg_r",
    Gnbu => "gnbu",
    GnbuR => "gnbu_r",
    Gnuplot => "gnuplot",
    Gnuplot2 => "gnuplot2",
    Gnuplot2R => "gnuplot2_r",
    GnuplotR => "gnuplot_r",
    Gray => "gray",
    GrayR => "gray_r",
    Greens => "greens",
    GreensR => "greens_r",
    Greys => "greys",
    GreysR => "greys_r",
    Haline => "haline",
    HalineR => "haline_r",
    Hot => "hot",
    HotR => "hot_r",
    Hsv => "hsv",
    HsvR => "hsv_r",
    Ice => "ice",
    IceR => "ice_r",
    Inferno => "inferno",
    InfernoR => "inferno_r",
    Jet => "jet",
    JetR => "jet_r",
    Magma => "magma",
    MagmaR => "magma_r",
    Matter => "matter",
    MatterR => "matter_r",
    NipySpectral => "nipy_spectral",
    NipySpectralR => "nipy_spectral_r",
    Ocean => "ocean",
    OceanR => "ocean_r",
    Oranges => "oranges",
    OrangesR => "oranges_r",
    Orrd => "orrd",
    OrrdR => "orrd_r",
    Oxy => "oxy",
    OxyR => "oxy_r",
    Paired => "paired",
    PairedR => "paired_r",
    Pastel1 => "pastel1",
    Pastel1R => "pastel1_r",
    Pastel2 => "pastel2",
    Pastel2R => "pastel2_r",
    Phase => "phase",
    PhaseR => "phase_r",
    Pink => "pink",
    PinkR => "pink_r",
    Piyg => "piyg",
    PiygR => "piyg_r",
    Plasma => "plasma",
    PlasmaR => "plasma_r",
    Prgn => "prgn",
    PrgnR => "prgn_r",
    Prism => "prism",
    PrismR => "prism_r",
    Pubu => "pubu",
    PubuR => "pubu_r",
    Pubugn => "pubugn",
    PubugnR => "pubugn_r",
    Puor => "puor",
    PuorR => "puor_r",
    Purd => "purd",
    PurdR => "purd_r",
    Purples => "purples",
    PurplesR => "purples_r",
    Rain => "rain",
    RainR => "rain_r",
    Rainbow => "rainbow",
    RainbowR => "rainbow_r",
    Rdbu => "rdbu",
    RdbuR => "rdbu_r",
    Rdgy => "rdgy",
    RdgyR => "rdgy_r",
    Rdpu => "rdpu",
    RdpuR => "rdpu_r",
    Rdylbu => "rdylbu",
    RdylbuR => "rdylbu_r",
    Rdylgn => "rdylgn",
    RdylgnR => "rdylgn_r",
    Reds => "reds",
    RedsR => "reds_r",
    Rplumbo => "rplumbo",
    Schwarzwald => "schwarzwald",
    Seismic => "seismic",
    SeismicR => "seismic_r",
    Set1 => "set1",
    Set1R => "set1_r",
    Set2 => "set2",
    Set2R => "set2_r",
    Set3 => "set3",
    Set3R => "set3_r",
    Solar => "solar",
    SolarR => "solar_r",
    Spectral => "spectral",
    SpectralR => "spectral_r",
    Speed => "speed",
    SpeedR => "speed_r",
    Spring => "spring",
    SpringR => "spring_r",
    Summer => "summer",
    SummerR => "summer_r",
    Tab10 => "tab10",
    Tab10R => "tab10_r",
    Tab20 => "tab20",
    Tab20R => "tab20_r",
    Tab20b => "tab20b",
    Tab20bR => "tab20b_r",
    Tab20c => "tab20c",
    Tab20cR => "tab20c_r",
    Tarn => "tarn",
    TarnR => "tarn_r",
    Tempo => "tempo",
    TempoR => "tempo_r",
    Terrain => "terrain",
    TerrainR => "terrain_r",
    Thermal => "thermal",
    ThermalR => "thermal_r",
    Topo => "topo",
    TopoR => "topo_r",
    Turbid => "turbid",
    TurbidR => "turbid_r",
    Turbo => "turbo",
    TurboR => "turbo_r",
    Twilight => "twilight",
    TwilightR => "twilight_r",
    TwilightShifted => "twilight_shifted",
    TwilightShiftedR => "twilight_shifted_r",
    Viridis => "viridis",
    ViridisR => "viridis_r",
    Winter => "winter",
    WinterR => "winter_r",
    Wistia => "wistia",
    WistiaR => "wistia_r",
    Ylgn => "ylgn",
    YlgnR => "ylgn_r",
    Ylgnbu => "ylgnbu",
    YlgnbuR => "ylgnbu_r",
    Ylorbr => "ylorbr",
    YlorbrR => "ylorbr_r",
    Ylorrd => "ylorrd",
    YlorrdR => "ylorrd_r",
}

const MAX_NAME_LEN: usize = "twilight_shifted_r".len();

/// Spellings that are not catalog names but alias a catalog colormap.
const ALIASES: &[(&str, ColormapName)] =
    &[("grey", ColormapName::Gray), ("ndvi", ColormapName::Rdylgn)];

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
    pub const Grey: Self = Self::Gray;

    /// Alias of [`ColormapName::Rdylgn`] (TiTiler's `ndvi` spelling).
    #[allow(non_upper_case_globals)]
    pub const Ndvi: Self = Self::Rdylgn;

    /// Parse a colormap name (convenience wrapper over [`std::str::FromStr`]).
    #[inline]
    pub fn parse(s: &str) -> Result<Self, ColormapError> {
        s.parse()
    }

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
    /// aliases `grey` and `ndvi` are accepted. Unknown names are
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
