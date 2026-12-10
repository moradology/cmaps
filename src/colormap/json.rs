//! TiTiler custom JSON colormaps (`json` feature).

use super::{ColormapSpace, CustomColormap};
use crate::error::{ColormapError, ColormapErrorKind};
use serde_json::Value;

/// How to read a TiTiler custom colormap JSON document.
///
/// An array (`[[[min, max], color], ...]`) is always an interval map; the kind decides what an
/// object (`{"key": color, ...}`) is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum JsonKind {
    /// An object is a discrete class map with integer keys (TiTiler's default).
    #[default]
    Discrete,
    /// An object is a linear ramp with numeric stop keys, blended in the given space
    /// (TiTiler's `colormap_type=linear`).
    Linear(ColormapSpace),
}

fn invalid_entry(message: String) -> ColormapError {
    ColormapError::new(ColormapErrorKind::InvalidEntry, message)
}

/// Parse a single RGBA channel: an integer or integral float in `0..=255`.
fn parse_channel(v: &Value) -> Option<u8> {
    if let Some(u) = v.as_u64() {
        return u8::try_from(u).ok();
    }
    let f = v.as_f64()?;
    (f.fract() == 0.0 && (0.0..=255.0).contains(&f)).then_some(f as u8)
}

/// Parse a TiTiler colour: `[r, g, b]` / `[r, g, b, a]` (integers or integral floats in
/// `0..=255`) or hex `"#rgb"` / `"#rgba"` / `"#rrggbb"` / `"#rrggbbaa"` (the `#` is optional).
fn parse_rgba(v: &Value) -> Option<[u8; 4]> {
    if let Some(arr) = v.as_array() {
        if !(3..=4).contains(&arr.len()) {
            return None;
        }
        let mut rgba = [255u8; 4];
        for (slot, channel) in rgba.iter_mut().zip(arr) {
            *slot = parse_channel(channel)?;
        }
        return Some(rgba);
    }
    let trimmed = v.as_str()?.trim();
    let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let nibble = |i: usize| u8::from_str_radix(&hex[i..=i], 16).ok();
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    let mut rgba = [255u8; 4];
    match hex.len() {
        3 | 4 => {
            for (k, slot) in rgba.iter_mut().take(hex.len()).enumerate() {
                let n = nibble(k)?;
                *slot = (n << 4) | n;
            }
        }
        6 | 8 => {
            for (k, slot) in rgba.iter_mut().take(hex.len() / 2).enumerate() {
                *slot = byte(2 * k)?;
            }
        }
        _ => return None,
    }
    Some(rgba)
}

/// A JSON key, shortened for error messages.
fn shown(k: &str) -> std::borrow::Cow<'_, str> {
    const MAX_CHARS: usize = 64;
    match k.char_indices().nth(MAX_CHARS) {
        Some((idx, _)) => std::borrow::Cow::Owned(format!("{}...", &k[..idx])),
        None => std::borrow::Cow::Borrowed(k),
    }
}

const COLOR_FORMS: &str = "expected [r,g,b(,a)] or #rgb(a)/#rrggbb(aa)";

impl CustomColormap {
    /// Largest custom colormap JSON text accepted by [`Self::from_json`] (1 MiB).
    pub const MAX_JSON_BYTES: usize = 1 << 20;

    /// Parse a TiTiler custom JSON colormap: an object of `{"key": color}` (discrete, or a
    /// linear ramp with [`JsonKind::Linear`]) or an array of `[[min, max], color]` intervals.
    ///
    /// Errors, by [`ColormapErrorKind`]: `TooLarge` for text over [`Self::MAX_JSON_BYTES`]
    /// (checked before parsing), `InvalidJson` for malformed JSON or a document that is
    /// neither object nor array, `Empty` for `{}` / `[]` (TiTiler's "no colormap"),
    /// `TooManyEntries` above [`Self::MAX_ENTRIES`], and `InvalidEntry` for a bad key, bound
    /// or colour.
    ///
    /// ```
    /// use cmaps::{ColormapErrorKind, ColormapSpace, CustomColormap, JsonKind};
    ///
    /// let classes = CustomColormap::from_json(r##"{"1": "#ff0000", "2": [0, 0, 255]}"##, JsonKind::Discrete)?;
    /// assert_eq!(classes.color_at(1.0), [255, 0, 0, 255]);
    ///
    /// let ramp = CustomColormap::from_json(
    ///     r##"{"0": "#000", "10": "#fff"}"##,
    ///     JsonKind::Linear(ColormapSpace::Srgb),
    /// )?;
    /// assert_eq!(ramp.color_at(5.0), [128, 128, 128, 255]);
    ///
    /// let none = CustomColormap::from_json("{}", JsonKind::Discrete).unwrap_err();
    /// assert_eq!(none.kind(), ColormapErrorKind::Empty);
    /// # Ok::<(), cmaps::ColormapError>(())
    /// ```
    pub fn from_json(s: &str, kind: JsonKind) -> Result<Self, ColormapError> {
        if s.len() > Self::MAX_JSON_BYTES {
            return Err(ColormapError::new(
                ColormapErrorKind::TooLarge,
                format!(
                    "colormap JSON is {} bytes (max {})",
                    s.len(),
                    Self::MAX_JSON_BYTES
                ),
            ));
        }
        let value: Value = serde_json::from_str(s).map_err(|e| {
            ColormapError::new(
                ColormapErrorKind::InvalidJson,
                format!("invalid colormap JSON: {e}"),
            )
        })?;
        Self::from_json_value(&value, kind)
    }

    /// [`Self::from_json`] for an already-decoded document (no `TooLarge` check).
    pub fn from_json_value(v: &Value, kind: JsonKind) -> Result<Self, ColormapError> {
        let len = match v {
            Value::Object(obj) => obj.len(),
            Value::Array(arr) => arr.len(),
            _ => {
                return Err(ColormapError::new(
                    ColormapErrorKind::InvalidJson,
                    "colormap JSON must be an object {key: color} or an interval array \
                     [[[min, max], color], ...]",
                ));
            }
        };
        if len == 0 {
            return Err(ColormapError::new(
                ColormapErrorKind::Empty,
                "colormap JSON must contain at least one entry",
            ));
        }
        if len > Self::MAX_ENTRIES {
            return Err(ColormapError::new(
                ColormapErrorKind::TooManyEntries,
                format!("colormap has {len} entries (max {})", Self::MAX_ENTRIES),
            ));
        }
        match (v, kind) {
            (Value::Object(obj), JsonKind::Discrete) => {
                let entries = obj
                    .iter()
                    .map(|(k, c)| {
                        let key = k.trim().parse::<i64>().map_err(|_| {
                            invalid_entry(format!(
                                "invalid discrete colormap key '{}': expected an integer",
                                shown(k)
                            ))
                        })?;
                        let rgba = parse_rgba(c).ok_or_else(|| {
                            invalid_entry(format!(
                                "invalid color for colormap key '{}': {COLOR_FORMS}",
                                shown(k)
                            ))
                        })?;
                        Ok((key, rgba))
                    })
                    .collect::<Result<Vec<_>, ColormapError>>()?;
                Self::discrete(entries)
            }
            (Value::Object(obj), JsonKind::Linear(space)) => {
                let stops = obj
                    .iter()
                    .map(|(k, c)| {
                        let key = k
                            .trim()
                            .parse::<f64>()
                            .ok()
                            .filter(|key| key.is_finite())
                            .ok_or_else(|| {
                                invalid_entry(format!(
                                    "invalid linear colormap stop key '{}': expected a finite number",
                                    shown(k)
                                ))
                            })?;
                        let rgba = parse_rgba(c).ok_or_else(|| {
                            invalid_entry(format!(
                                "invalid color for colormap stop '{}': {COLOR_FORMS}",
                                shown(k)
                            ))
                        })?;
                        Ok((key, rgba))
                    })
                    .collect::<Result<Vec<_>, ColormapError>>()?;
                Self::linear(stops, space)
            }
            (Value::Array(arr), _) => {
                let spans = arr
                    .iter()
                    .map(parse_interval)
                    .collect::<Result<Vec<_>, ColormapError>>()?;
                Self::intervals(spans)
            }
            _ => unreachable!("non-container JSON was rejected above"),
        }
    }
}

/// One `[[min, max], color]` interval entry.
fn parse_interval(item: &Value) -> Result<(f64, f64, [u8; 4]), ColormapError> {
    let [bounds, color] = item.as_array().map(Vec::as_slice).unwrap_or_default() else {
        return Err(invalid_entry(
            "interval colormap entries must be [[min, max], color]".into(),
        ));
    };
    let [lo, hi] = bounds.as_array().map(Vec::as_slice).unwrap_or_default() else {
        return Err(invalid_entry(
            "interval colormap bounds must be [min, max]".into(),
        ));
    };
    let (Some(lo), Some(hi)) = (lo.as_f64(), hi.as_f64()) else {
        return Err(invalid_entry("interval bounds must be numbers".into()));
    };
    let rgba = parse_rgba(color)
        .ok_or_else(|| invalid_entry(format!("invalid interval color: {COLOR_FORMS}")))?;
    Ok((lo, hi, rgba))
}

#[cfg(test)]
mod tests;
