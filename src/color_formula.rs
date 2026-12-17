//! `rio-color` style color formulas (`Gamma`, `Sigmoidal`, `Saturation`) compiled to LUTs.

use crate::error::{ColorFormulaError, ColorFormulaErrorKind};

/// A set of the `R`, `G`, `B` channels a [`ColorFormula`] operation applies to.
///
/// Combine with `|`; converts to and from `[bool; 3]` (`[R, G, B]`), so existing array
/// arguments keep working wherever `impl Into<Channels>` is accepted.
///
/// ```
/// use cmaps::{Channels, ColorFormula};
///
/// let warm = Channels::R | Channels::B;
/// assert_eq!(<[bool; 3]>::from(warm), [true, false, true]);
/// assert_eq!(Channels::from([true, true, true]), Channels::RGB);
///
/// let a = ColorFormula::gamma(Channels::RGB, 1.5)?;
/// let b = ColorFormula::gamma([true; 3], 1.5)?; // arrays still work
/// assert_eq!(a, b);
/// # Ok::<(), cmaps::ColorFormulaError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Channels([bool; 3]);

impl Channels {
    /// No channels.
    pub const NONE: Self = Self([false; 3]);
    /// The red channel.
    pub const R: Self = Self([true, false, false]);
    /// The green channel.
    pub const G: Self = Self([false, true, false]);
    /// The blue channel.
    pub const B: Self = Self([false, false, true]);
    /// All three channels.
    pub const RGB: Self = Self([true; 3]);

    /// Whether no channel is selected.
    #[inline]
    pub const fn is_empty(self) -> bool {
        !(self.0[0] || self.0[1] || self.0[2])
    }
}

impl std::ops::BitOr for Channels {
    type Output = Self;
    #[inline]
    fn bitor(self, rhs: Self) -> Self {
        Self(std::array::from_fn(|i| self.0[i] | rhs.0[i]))
    }
}

impl std::ops::BitOrAssign for Channels {
    #[inline]
    fn bitor_assign(&mut self, rhs: Self) {
        *self = *self | rhs;
    }
}

impl From<Channels> for [bool; 3] {
    #[inline]
    fn from(c: Channels) -> Self {
        c.0
    }
}

impl From<[bool; 3]> for Channels {
    #[inline]
    fn from(flags: [bool; 3]) -> Self {
        Self(flags)
    }
}

#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::large_enum_variant)] // Inline 3x256 LUT avoids pointer chasing per pixel
enum ColorStage {
    /// One table per channel, R, G, B.
    Lut([[u8; 256]; 3]),
    Saturation(f64),
}

/// Precompiled `rio-color` color-formula pipeline (supports `Gamma`, `Sigmoidal`, and
/// `Saturation`, with either space-separated or comma-separated ops, e.g.
/// `"Gamma RGB 1.5 Sigmoidal RGB 15 0.35 Saturation 1.2"`).
///
/// Consecutive LUT ops (`Gamma` & `Sigmoidal`) are fused into 3x 256-byte LUTs while preserving
/// exact left-to-right ordering around `Saturation` stages. Results match rio-tiler /
/// `color-operations` byte for byte.
///
/// ```
/// use cmaps::{ColorFormula, Transparent};
///
/// let f: ColorFormula = "Gamma RGB 1.5, Saturation 1.2".parse()?;
/// let one = f.apply([200, 100, 50]);
///
/// let mut buf = vec![200, 100, 50, 255, 9, 9, 9, 0];
/// f.apply_rgba(buf.as_chunks_mut::<4>().0, Transparent::Skip);
/// assert_eq!(buf[..3], one);
/// assert_eq!(buf[4..], [9, 9, 9, 0], "alpha-0 pixel left alone");
/// # Ok::<(), cmaps::ColorFormulaError>(())
/// ```
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ColorFormula {
    stages: Vec<ColorStage>,
}

/// What [`ColorFormula::apply_rgba`] does with fully transparent (alpha `0`) pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Transparent {
    /// Leave alpha-`0` pixels untouched (they are nodata).
    Skip,
    /// Grade every pixel regardless of alpha.
    Process,
}

/// A formula that runs as one pass: an optional fused per-channel LUT followed by an optional
/// LCH saturation factor (see [`ColorFormula::as_single_pass`]). Suited to a GPU shader.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct SinglePass<'a> {
    /// R, G and B tables, applied first.
    pub luts: Option<[&'a [u8; 256]; 3]>,
    /// LCH chroma factor, applied after the tables.
    pub saturation: Option<f32>,
}

fn bad_argument(message: impl Into<String>) -> ColorFormulaError {
    ColorFormulaError::new(ColorFormulaErrorKind::BadArgument, message)
}

/// Which of R, G, B a channel specifier such as `RGB`, `R` or `13` selects.
fn parse_channels(tok: &str) -> Result<[bool; 3], ColorFormulaError> {
    let mut chosen = [false; 3];
    for ch in tok.chars() {
        match ch.to_ascii_uppercase() {
            ',' => continue,
            'R' | '1' => chosen[0] = true,
            'G' | '2' => chosen[1] = true,
            'B' | '3' => chosen[2] = true,
            other => {
                let shown: String = tok.chars().take(32).collect();
                return Err(bad_argument(format!(
                    "invalid color formula channel '{other}' in '{shown}' (expected R, G, B, or 1, 2, 3)"
                )));
            }
        }
    }
    Ok(chosen)
}

fn separator(c: char) -> bool {
    c.is_whitespace() || c == ','
}

fn next_field<'a>(rest: &mut &'a str) -> Option<&'a str> {
    let input = rest.trim_start_matches(separator);
    let (field, tail) = input.split_once(separator).unwrap_or((input, ""));
    *rest = tail;
    (!field.is_empty()).then_some(field)
}

/// Keep commas within a channel word if all numeric arguments follow it.
/// Otherwise they separate arguments, as in `Sigmoidal RGB,10 0.5`.
fn next_selector<'a>(rest: &mut &'a str, numbers: usize) -> Option<&'a str> {
    let input = rest.trim_start_matches(separator);
    if let Some((word, tail)) = input.split_once(char::is_whitespace)
        && word.contains(',')
        && word
            .chars()
            .all(|c| matches!(c.to_ascii_lowercase(), 'r' | 'g' | 'b' | '0'..='9' | ','))
    {
        let mut lookahead = tail;
        if (0..numbers)
            .all(|_| next_field(&mut lookahead).is_some_and(|s| s.parse::<f64>().is_ok()))
        {
            *rest = tail;
            return Some(word);
        }
    }
    next_field(rest)
}

/// Parse a numeric argument, naming it in the error.
fn parse_number(tok: &str, what: &str) -> Result<f64, ColorFormulaError> {
    tok.parse()
        .map_err(|_| bad_argument(format!("invalid {what}")))
}

/// rio-tiler's step for one operation: the byte as a fraction of 255 in double precision
/// (`to_math_type`), the operation, and back to a byte by truncation (`scale_dtype`).
///
/// Non-finite results (for example negative sigmoidal contrast where `inner` cancels to `0.0`
/// at `x = 1.0` and produces `+inf`) map to `0` rather than Rust's saturating `255`, matching
/// `color-operations` 0.4.0 + NumPy's `astype(np.uint8)`.
fn op_lut(op: impl Fn(f64) -> f64) -> [u8; 256] {
    std::array::from_fn(|i| {
        let scaled = op(i as f64 / 255.0) * 255.0;
        if scaled.is_finite() { scaled as u8 } else { 0 }
    })
}

/// LUT operations seen since the last `Saturation` (or the start), not yet emitted.
#[allow(clippy::large_enum_variant)] // One short-lived value per parse, on the stack
enum Pending {
    /// None: nothing to emit.
    Identity,
    /// The composition of the operations so far, one table a channel.
    Luts([[u8; 256]; 3]),
}

impl Pending {
    /// One more operation on the chosen channels: its table after the ones before, which is
    /// rio-tiler's byte after byte.
    fn then(&mut self, channels: [bool; 3], op: &[u8; 256]) {
        if let Self::Identity = self {
            *self = Self::Luts([std::array::from_fn(|i| i as u8); 3]);
        }
        let Self::Luts(luts) = self else {
            unreachable!("set just above")
        };
        for (lut, chosen) in luts.iter_mut().zip(channels) {
            if chosen {
                for v in lut.iter_mut() {
                    *v = op[usize::from(*v)];
                }
            }
        }
    }

    /// Emit the pending tables as one stage, if any, and start over.
    fn flush(&mut self, stages: &mut Vec<ColorStage>) {
        if let Self::Luts(luts) = std::mem::replace(self, Self::Identity) {
            stages.push(ColorStage::Lut(luts));
        }
    }
}

/// color-operations' `sigmoidal`, term for term: positive contrast raises contrast, negative
/// lowers it (the inverse curve).
fn sigmoidal(contrast: f64, bias: f64) -> impl Fn(f64) -> f64 {
    let (alpha, beta) = (if bias == 0.0 { f64::EPSILON } else { bias }, contrast);
    move |x: f64| -> f64 {
        if beta > 0.0 {
            let numerator =
                1.0 / (1.0 + (beta * (alpha - x)).exp()) - 1.0 / (1.0 + (beta * alpha).exp());
            let denominator =
                1.0 / (1.0 + (beta * (alpha - 1.0)).exp()) - 1.0 / (1.0 + (beta * alpha).exp());
            numerator / denominator
        } else {
            let inner = (x / (1.0 + (beta * alpha - beta).exp()))
                - (x / (1.0 + (beta * alpha).exp()))
                + (1.0 / (1.0 + (beta * alpha).exp()));
            ((beta * alpha) - ((1.0 / inner) - 1.0).ln()) / beta
        }
    }
}

impl ColorFormula {
    /// Longest formula text accepted, in bytes.
    pub const MAX_LEN: usize = 2048;

    /// Most stages a formula may compile to (each `Saturation` and each run of LUT
    /// operations between them is one stage).
    pub const MAX_STAGES: usize = 32;

    /// The identity formula (leaves every pixel unchanged). Same as [`Default::default`].
    #[inline]
    pub const fn identity() -> Self {
        Self { stages: Vec::new() }
    }

    /// Returns `true` when this formula has no operations and leaves every pixel unchanged.
    #[inline]
    pub fn is_identity(&self) -> bool {
        self.stages.is_empty()
    }

    /// Build a single `Gamma` operation on the selected `[R, G, B]` channels.
    ///
    /// Errors with [`ColorFormulaErrorKind::BadArgument`] if `value` is not finite or `<= 0.0`.
    pub fn gamma(channels: impl Into<Channels>, value: f64) -> Result<Self, ColorFormulaError> {
        let channels = <[bool; 3]>::from(channels.into());
        if !value.is_finite() || value <= 0.0 {
            return Err(bad_argument("gamma value must be a finite number > 0"));
        }
        if !channels.iter().any(|&c| c) {
            return Ok(Self::identity());
        }
        let inv_g = 1.0 / value;
        let mut pending = Pending::Identity;
        pending.then(channels, &op_lut(|x| x.powf(inv_g)));
        let mut stages = Vec::with_capacity(1);
        pending.flush(&mut stages);
        Ok(Self { stages })
    }

    /// Build a single `Sigmoidal` contrast operation on the selected `[R, G, B]` channels.
    ///
    /// Errors with [`ColorFormulaErrorKind::BadArgument`] if `contrast` or `bias` is not finite,
    /// or if `bias` is outside `[-f64::EPSILON, 1.0 + f64::EPSILON]` (matching `rio-color` /
    /// `color-operations`). Near-zero contrast (`contrast.abs() < 1e-12`) or all-`false`
    /// channels yields the identity formula.
    pub fn sigmoidal(
        channels: impl Into<Channels>,
        contrast: f64,
        bias: f64,
    ) -> Result<Self, ColorFormulaError> {
        let channels = <[bool; 3]>::from(channels.into());
        if !contrast.is_finite() || !bias.is_finite() {
            return Err(bad_argument("sigmoidal contrast and bias must be finite"));
        }
        if !(-f64::EPSILON..=1.0 + f64::EPSILON).contains(&bias) {
            return Err(bad_argument("sigmoidal bias must be in [0, 1]"));
        }
        if contrast.abs() < 1e-12 || !channels.iter().any(|&c| c) {
            return Ok(Self::identity());
        }
        let mut pending = Pending::Identity;
        pending.then(channels, &op_lut(sigmoidal(contrast, bias)));
        let mut stages = Vec::with_capacity(1);
        pending.flush(&mut stages);
        Ok(Self { stages })
    }

    /// Build a single LCH `Saturation` operation.
    ///
    /// Negative values invert chroma, matching `rio-color` / `color-operations`. Errors with
    /// [`ColorFormulaErrorKind::BadArgument`] if `proportion` is not finite.
    pub fn saturation(proportion: f64) -> Result<Self, ColorFormulaError> {
        if !proportion.is_finite() {
            return Err(bad_argument("saturation value must be finite"));
        }
        Ok(Self {
            stages: vec![ColorStage::Saturation(proportion)],
        })
    }

    /// Compose `self` followed by `next`, fusing adjacent LUT stages just as [`Self::parse`] does.
    ///
    /// Errors with [`ColorFormulaErrorKind::TooManyStages`] if the combined pipeline would exceed
    /// [`Self::MAX_STAGES`].
    pub fn then(mut self, next: Self) -> Result<Self, ColorFormulaError> {
        if matches!(
            (self.stages.last(), next.stages.first()),
            (Some(ColorStage::Lut(_)), Some(ColorStage::Lut(_)))
        ) {
            let mut next_stages = next.stages.into_iter();
            if let (Some(ColorStage::Lut(dst)), Some(ColorStage::Lut(src))) =
                (self.stages.last_mut(), next_stages.next())
            {
                for (d, s) in dst.iter_mut().zip(&src) {
                    for v in d.iter_mut() {
                        *v = s[usize::from(*v)];
                    }
                }
            }
            self.stages.extend(next_stages);
        } else {
            self.stages.extend(next.stages);
        }
        if self.stages.len() > Self::MAX_STAGES {
            return Err(ColorFormulaError::new(
                ColorFormulaErrorKind::TooManyStages,
                format!(
                    "color formula has {} stages (max {})",
                    self.stages.len(),
                    Self::MAX_STAGES
                ),
            ));
        }
        Ok(self)
    }

    /// Parse and compile a formula such as `"Gamma RGB 1.5 Sigmoidal RGB 15 0.35 Saturation 1.2"`.
    ///
    /// Channels can be compact or comma-separated within one word (`rg`, `R,G`,
    /// or `1,2`). Commas between operations are optional.
    ///
    /// Errors, by [`ColorFormulaErrorKind`]: `TooLong` past [`Self::MAX_LEN`] bytes,
    /// `TooManyStages` past [`Self::MAX_STAGES`] stages, `UnknownOp` for an operation other
    /// than `Gamma` / `Sigmoidal` / `Saturation`, and `BadArgument` for a missing or invalid
    /// channel specifier or number. The empty formula is the identity.
    pub fn parse(formula: &str) -> Result<Self, ColorFormulaError> {
        if formula.len() > Self::MAX_LEN {
            return Err(ColorFormulaError::new(
                ColorFormulaErrorKind::TooLong,
                format!(
                    "color formula length ({}) exceeds limit ({})",
                    formula.len(),
                    Self::MAX_LEN
                ),
            ));
        }
        let mut rest = formula;
        let mut stages = Vec::new();
        let mut pending = Pending::Identity;
        while let Some(op) = next_field(&mut rest) {
            let mut args = |n: usize, usage: &str| -> Result<Vec<&str>, ColorFormulaError> {
                let args: Vec<&str> = (0..n)
                    .map_while(|i| {
                        if i == 0 && n > 1 {
                            next_selector(&mut rest, n - 1)
                        } else {
                            next_field(&mut rest)
                        }
                    })
                    .collect();
                if args.len() == n {
                    Ok(args)
                } else {
                    Err(bad_argument(format!(
                        "missing arguments (expected `{usage}`)"
                    )))
                }
            };
            match op.to_ascii_lowercase().as_str() {
                "gamma" => {
                    let a = args(2, "Gamma <R|G|B|RGB> <value>")?;
                    let channels = parse_channels(a[0])?;
                    let g = parse_number(a[1], "gamma value")?;
                    if !g.is_finite() || g <= 0.0 {
                        return Err(bad_argument("gamma value must be a finite number > 0"));
                    }
                    // color-operations' `gamma`: `arr ** (1.0 / g)`.
                    let inv_g = 1.0 / g;
                    pending.then(channels, &op_lut(|x| x.powf(inv_g)));
                }
                "sigmoidal" => {
                    let a = args(3, "Sigmoidal <R|G|B|RGB> <contrast> <bias>")?;
                    let channels = parse_channels(a[0])?;
                    let contrast = parse_number(a[1], "sigmoidal contrast")?;
                    let bias = parse_number(a[2], "sigmoidal bias")?;
                    if !contrast.is_finite() || !bias.is_finite() {
                        return Err(bad_argument("sigmoidal contrast and bias must be finite"));
                    }
                    if !(-f64::EPSILON..=1.0 + f64::EPSILON).contains(&bias) {
                        return Err(bad_argument("sigmoidal bias must be in [0, 1]"));
                    }
                    if contrast.abs() >= 1e-12 {
                        pending.then(channels, &op_lut(sigmoidal(contrast, bias)));
                    }
                }
                "saturation" => {
                    let a = args(1, "Saturation <proportion>")?;
                    let sat = parse_number(a[0], "saturation value")?;
                    if !sat.is_finite() {
                        return Err(bad_argument("saturation value must be finite"));
                    }
                    pending.flush(&mut stages);
                    stages.push(ColorStage::Saturation(sat));
                }
                _ => {
                    let shown: String = op.chars().take(32).collect();
                    return Err(ColorFormulaError::new(
                        ColorFormulaErrorKind::UnknownOp,
                        format!("unsupported color formula op '{shown}'"),
                    ));
                }
            }
        }
        pending.flush(&mut stages);
        if stages.len() > Self::MAX_STAGES {
            return Err(ColorFormulaError::new(
                ColorFormulaErrorKind::TooManyStages,
                format!(
                    "color formula has {} stages (max {})",
                    stages.len(),
                    Self::MAX_STAGES
                ),
            ));
        }
        Ok(Self { stages })
    }

    /// The formula as one pass (an optional fused LUT, then an optional saturation), or `None`
    /// when LUT operations follow a `Saturation`, there are several saturations, or the
    /// saturation factor is not representable as a finite `f32`.
    #[inline]
    pub fn as_single_pass(&self) -> Option<SinglePass<'_>> {
        fn luts([r, g, b]: &[[u8; 256]; 3]) -> Option<[&[u8; 256]; 3]> {
            Some([r, g, b])
        }
        let sat32 = |s: f64| Some(s as f32).filter(|s| s.is_finite());
        let (luts, saturation) = match self.stages.as_slice() {
            [] => (None, None),
            [ColorStage::Lut(l)] => (luts(l), None),
            [ColorStage::Saturation(s)] => (None, Some(sat32(*s)?)),
            [ColorStage::Lut(l), ColorStage::Saturation(s)] => (luts(l), Some(sat32(*s)?)),
            _ => return None,
        };
        Some(SinglePass { luts, saturation })
    }

    /// Apply the formula to one RGB pixel.
    #[inline(always)]
    pub fn apply(&self, rgb: [u8; 3]) -> [u8; 3] {
        let [mut r, mut g, mut b] = rgb;
        for stage in &self.stages {
            match stage {
                ColorStage::Lut([lr, lg, lb]) => {
                    r = lr[usize::from(r)];
                    g = lg[usize::from(g)];
                    b = lb[usize::from(b)];
                }
                ColorStage::Saturation(sat) => {
                    // Match `rio-color` LCH saturation: sRGB -> linear RGB -> CIE XYZ (D65) ->
                    // CIE Lab -> scale chroma `(a, b) *= sat` (exact equivalent of `C *= sat` at
                    // constant hue `H`) -> CIE XYZ -> linear RGB -> sRGB.
                    let lin_lut = crate::srgb::srgb_to_linear_f64();
                    [r, g, b] = apply_lch_saturation([r, g, b], *sat, lin_lut);
                }
            }
        }
        [r, g, b]
    }

    /// Multi-stage apply using an already-hoisted sRGB-to-linear table.
    #[inline(always)]
    fn apply_with_lut(&self, rgb: [u8; 3], lin_lut: &[f64; 256]) -> [u8; 3] {
        let [mut r, mut g, mut b] = rgb;
        for stage in &self.stages {
            match stage {
                ColorStage::Lut([lr, lg, lb]) => {
                    r = lr[usize::from(r)];
                    g = lg[usize::from(g)];
                    b = lb[usize::from(b)];
                }
                ColorStage::Saturation(sat) => {
                    [r, g, b] = apply_lch_saturation([r, g, b], *sat, lin_lut);
                }
            }
        }
        [r, g, b]
    }

    /// Apply the formula in place to RGB pixels. From a byte buffer use
    /// `buf.as_chunks_mut::<3>().0` (any trailing partial pixel stays with the caller).
    pub fn apply_rgb(&self, px: &mut [[u8; 3]]) {
        match self.stages.as_slice() {
            [] => {}
            [ColorStage::Lut([lr, lg, lb])] => {
                // Hoisted single-LUT path (the common Gamma / Sigmoidal case).
                for [r, g, b] in px {
                    *r = lr[usize::from(*r)];
                    *g = lg[usize::from(*g)];
                    *b = lb[usize::from(*b)];
                }
            }
            [ColorStage::Saturation(sat)] => {
                let lin_lut = crate::srgb::srgb_to_linear_f64();
                let sat = *sat;
                for p in px {
                    *p = apply_lch_saturation(*p, sat, lin_lut);
                }
            }
            [ColorStage::Lut([lr, lg, lb]), ColorStage::Saturation(sat)] => {
                // Hoisted single-pass LUT + Saturation combo.
                let lin_lut = crate::srgb::srgb_to_linear_f64();
                let sat = *sat;
                for [r, g, b] in px {
                    let mapped = [
                        lr[usize::from(*r)],
                        lg[usize::from(*g)],
                        lb[usize::from(*b)],
                    ];
                    [*r, *g, *b] = apply_lch_saturation(mapped, sat, lin_lut);
                }
            }
            _ => {
                let lin_lut = crate::srgb::srgb_to_linear_f64();
                for p in px {
                    *p = self.apply_with_lut(*p, lin_lut);
                }
            }
        }
    }

    /// Apply the formula in place to the colour of RGBA pixels; alpha is never changed.
    /// From a byte buffer use `buf.as_chunks_mut::<4>().0`.
    pub fn apply_rgba(&self, px: &mut [[u8; 4]], transparent: Transparent) {
        match transparent {
            Transparent::Skip => self.apply_rgba_inner::<true>(px),
            Transparent::Process => self.apply_rgba_inner::<false>(px),
        }
    }

    fn apply_rgba_inner<const SKIP: bool>(&self, px: &mut [[u8; 4]]) {
        match self.stages.as_slice() {
            [] => {}
            [ColorStage::Lut([lr, lg, lb])] => {
                for [r, g, b, a] in px {
                    if SKIP && *a == 0 {
                        continue;
                    }
                    *r = lr[usize::from(*r)];
                    *g = lg[usize::from(*g)];
                    *b = lb[usize::from(*b)];
                }
            }
            [ColorStage::Saturation(sat)] => {
                let lin_lut = crate::srgb::srgb_to_linear_f64();
                let sat = *sat;
                for [r, g, b, a] in px {
                    if SKIP && *a == 0 {
                        continue;
                    }
                    [*r, *g, *b] = apply_lch_saturation([*r, *g, *b], sat, lin_lut);
                }
            }
            [ColorStage::Lut([lr, lg, lb]), ColorStage::Saturation(sat)] => {
                let lin_lut = crate::srgb::srgb_to_linear_f64();
                let sat = *sat;
                for [r, g, b, a] in px {
                    if SKIP && *a == 0 {
                        continue;
                    }
                    let mapped = [
                        lr[usize::from(*r)],
                        lg[usize::from(*g)],
                        lb[usize::from(*b)],
                    ];
                    [*r, *g, *b] = apply_lch_saturation(mapped, sat, lin_lut);
                }
            }
            _ => {
                let lin_lut = crate::srgb::srgb_to_linear_f64();
                for [r, g, b, a] in px {
                    if SKIP && *a == 0 {
                        continue;
                    }
                    [*r, *g, *b] = self.apply_with_lut([*r, *g, *b], lin_lut);
                }
            }
        }
    }
}

impl std::str::FromStr for ColorFormula {
    type Err = ColorFormulaError;

    #[inline]
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

/// The byte rio-tiler makes of a linear value: sRGB companding, held to 0..1, times 255,
/// truncated. color-operations' `_xyz_to_rgb` and `scale_dtype`, term for term.
#[inline(always)]
fn lin_to_byte_exact(c: f64) -> u8 {
    let s = if c <= 0.0031308 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s.clamp(0.0, 1.0) * 255.0) as u8
}

/// [`lin_to_byte_exact`] without its power: `thresholds` (the shared sRGB-decode table where
/// entry `k` is the linear value of `k / 255`) places the value by binary search, and only a
/// value within a hair of an edge is worked out in full.
#[inline(always)]
fn lin_to_byte(c: f64, t: &[f64; 256]) -> u8 {
    let k = t[1..].partition_point(|edge| *edge <= c);
    let near = |edge: f64| (c - edge).abs() <= edge.abs() * 1e-9 + 1e-15;
    if near(t[k]) || (k < 255 && near(t[k + 1])) {
        return lin_to_byte_exact(c);
    }
    k as u8
}

/// color-operations' `Saturation`: sRGB -> CIE XYZ (D65) -> Lab -> LCH, chroma times `sat`,
/// and back, in double precision; then rio-tiler's truncation to a byte (`scale_dtype`).
/// Scaling chroma at constant hue is scaling Lab's `(a, b)`, which is what is done here.
#[inline(always)]
fn apply_lch_saturation([r, g, b]: [u8; 3], sat: f64, lin_lut: &[f64; 256]) -> [u8; 3] {
    const DELTA: f64 = 6.0 / 29.0;
    const T0: f64 = DELTA * DELTA * DELTA;
    const BINTERCEPT: f64 = 4.0 / 29.0;
    const XN: f64 = 0.95047;
    const ZN: f64 = 1.08883;
    let alpha: f64 = DELTA.powi(-2) / 3.0;
    let (rl, gl, bl) = (
        lin_lut[usize::from(r)],
        lin_lut[usize::from(g)],
        lin_lut[usize::from(b)],
    );
    // `cbrt` and a product where color-operations takes powers: a bit or two apart at
    // most, which moves a truncated byte about once in 10^13 values.
    let lab_f = |t: f64| {
        if t > T0 {
            t.cbrt()
        } else {
            alpha * t + BINTERCEPT
        }
    };
    let lab_f_inv = |t: f64| {
        if t > DELTA {
            t * t * t
        } else {
            3.0 * DELTA * DELTA * (t - BINTERCEPT)
        }
    };

    // sRGB -> CIE XYZ, relative to the white point
    let x = ((rl * 0.4124564) + (gl * 0.3575761) + (bl * 0.1804375)) / XN;
    let y = (rl * 0.2126729) + (gl * 0.7151522) + (bl * 0.0721750);
    let z = ((rl * 0.0193339) + (gl * 0.1191920) + (bl * 0.9503041)) / ZN;
    // XYZ -> Lab, chroma scaled.
    // Every 8-bit sRGB triple already reaches its exact {0, 255} asymptotic saturation limit
    // well before `1e50`; clamping prevents `lab_f_inv` cubic overflow and `inf - inf = NaN`.
    let sat = sat.clamp(-1e50, 1e50);
    let (fx, fy, fz) = (lab_f(x), lab_f(y), lab_f(z));
    let l = 116.0 * fy - 16.0;
    let a = 500.0 * (fx - fy) * sat;
    let b_lab = 200.0 * (fy - fz) * sat;
    // Lab -> XYZ
    let ty = (l + 16.0) / 116.0;
    let x2 = lab_f_inv(ty + a / 500.0) * XN;
    let y2 = lab_f_inv(ty);
    let z2 = lab_f_inv(ty - b_lab / 200.0) * ZN;
    // XYZ -> linear sRGB -> sRGB
    let rl2 = (x2 * 3.2404542) + (y2 * -1.5371385) + (z2 * -0.4985314);
    let gl2 = (x2 * -0.9692660) + (y2 * 1.8760108) + (z2 * 0.0415560);
    let bl2 = (x2 * 0.0556434) + (y2 * -0.2040259) + (z2 * 1.0572252);
    [
        lin_to_byte(rl2, lin_lut),
        lin_to_byte(gl2, lin_lut),
        lin_to_byte(bl2, lin_lut),
    ]
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod rio_tests;
