//! TiTiler custom JSON colormaps (`json` feature).

use super::{ColormapSpace, CustomColormap};
use crate::error::{ColormapError, ColormapErrorKind};
use serde::de::{self, Deserialize, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde_json::Value;
use std::fmt;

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

const BAD_CONTAINER_MSG: &str = "colormap JSON must be an object {key: color} or an interval \
     array [[[min, max], color], ...]";

/// Top-level JSON document deserialized directly in source order so numerically equivalent
/// object keys (e.g. `"1"` and `"01"`, or `"1"` and `"1.0"`) follow last-wins source order
/// regardless of whether `serde_json/preserve_order` is enabled.
enum RawDocument {
    Object {
        entries: Vec<(String, Value)>,
        total: usize,
    },
    Array {
        items: Vec<Value>,
        total: usize,
    },
    Other,
}

impl<'de> Deserialize<'de> for RawDocument {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct DocVisitor;

        impl<'de> Visitor<'de> for DocVisitor {
            type Value = RawDocument;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a JSON object or array")
            }

            fn visit_bool<E: de::Error>(self, _: bool) -> Result<Self::Value, E> {
                Ok(RawDocument::Other)
            }

            fn visit_i64<E: de::Error>(self, _: i64) -> Result<Self::Value, E> {
                Ok(RawDocument::Other)
            }

            fn visit_u64<E: de::Error>(self, _: u64) -> Result<Self::Value, E> {
                Ok(RawDocument::Other)
            }

            fn visit_f64<E: de::Error>(self, _: f64) -> Result<Self::Value, E> {
                Ok(RawDocument::Other)
            }

            fn visit_str<E: de::Error>(self, _: &str) -> Result<Self::Value, E> {
                Ok(RawDocument::Other)
            }

            fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
                Ok(RawDocument::Other)
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let mut items = Vec::new();
                let mut total = 0usize;
                while total < CustomColormap::MAX_ENTRIES {
                    let Some(item) = seq.next_element::<Value>()? else {
                        return Ok(RawDocument::Array { items, total });
                    };
                    items.push(item);
                    total += 1;
                }
                while seq.next_element::<IgnoredAny>()?.is_some() {
                    total += 1;
                }
                Ok(RawDocument::Array { items, total })
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut entries = Vec::new();
                let mut total = 0usize;
                while total < CustomColormap::MAX_ENTRIES {
                    let Some((k, v)) = map.next_entry::<String, Value>()? else {
                        return Ok(RawDocument::Object { entries, total });
                    };
                    entries.push((k, v));
                    total += 1;
                }
                while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {
                    total += 1;
                }
                Ok(RawDocument::Object { entries, total })
            }
        }

        deserializer.deserialize_any(DocVisitor)
    }
}

fn check_entry_count(len: usize) -> Result<(), ColormapError> {
    if len == 0 {
        return Err(ColormapError::new(
            ColormapErrorKind::Empty,
            "colormap JSON must contain at least one entry",
        ));
    }
    if len > CustomColormap::MAX_ENTRIES {
        return Err(ColormapError::new(
            ColormapErrorKind::TooManyEntries,
            format!(
                "colormap has {len} entries (max {})",
                CustomColormap::MAX_ENTRIES
            ),
        ));
    }
    Ok(())
}

fn parse_object_entries<'a>(
    entries: impl Iterator<Item = (&'a str, &'a Value)>,
    kind: JsonKind,
) -> Result<CustomColormap, ColormapError> {
    match kind {
        JsonKind::Discrete => {
            let parsed = entries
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
            CustomColormap::discrete(parsed)
        }
        JsonKind::Linear(space) => {
            let stops = entries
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
            CustomColormap::linear(stops, space)
        }
    }
}

fn parse_interval_array(arr: &[Value]) -> Result<CustomColormap, ColormapError> {
    let spans = arr
        .iter()
        .map(parse_interval)
        .collect::<Result<Vec<_>, ColormapError>>()?;
    CustomColormap::intervals(spans)
}

impl CustomColormap {
    /// Largest custom colormap JSON text accepted by [`Self::from_json`] (1 MiB).
    pub const MAX_JSON_BYTES: usize = 1 << 20;

    /// Parse a TiTiler custom JSON colormap: an object of `{"key": color}` (discrete, or a
    /// linear ramp with [`JsonKind::Linear`]) or an array of `[[min, max], color]` intervals.
    ///
    /// Object entries are read in JSON source order, so when duplicate or numerically equivalent
    /// keys appear (for example `"1"` and `"01"`, or `"1"` and `"1.0"`), the last entry in the
    /// document wins. Every entry is validated and counted toward [`Self::MAX_ENTRIES`] before
    /// de-duplication, matching [`Self::discrete`] and [`Self::linear`].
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
        // Reject non-container documents before `RawDocument::deserialize` so a downstream
        // `serde_json/arbitrary_precision` feature cannot route JSON numbers into `visit_map`.
        let first = s
            .trim_start_matches([' ', '\t', '\r', '\n'])
            .as_bytes()
            .first()
            .copied();
        if !matches!(first, Some(b'{' | b'[')) {
            serde_json::from_str::<IgnoredAny>(s).map_err(|e| {
                ColormapError::new(
                    ColormapErrorKind::InvalidJson,
                    format!("invalid colormap JSON: {e}"),
                )
            })?;
            return Err(ColormapError::new(
                ColormapErrorKind::InvalidJson,
                BAD_CONTAINER_MSG,
            ));
        }
        let doc: RawDocument = serde_json::from_str(s).map_err(|e| {
            ColormapError::new(
                ColormapErrorKind::InvalidJson,
                format!("invalid colormap JSON: {e}"),
            )
        })?;
        match doc {
            RawDocument::Object { entries, total } => {
                check_entry_count(total)?;
                parse_object_entries(entries.iter().map(|(k, v)| (k.as_str(), v)), kind)
            }
            RawDocument::Array { items, total } => {
                check_entry_count(total)?;
                parse_interval_array(&items)
            }
            RawDocument::Other => Err(ColormapError::new(
                ColormapErrorKind::InvalidJson,
                BAD_CONTAINER_MSG,
            )),
        }
    }

    /// [`Self::from_json`] for an already-decoded document (no `TooLarge` check).
    ///
    /// Note: [`serde_json::Value::Object`] has already collapsed exact duplicate keys during
    /// decoding and, unless `serde_json/preserve_order` is enabled, stores entries in
    /// lexicographical key order rather than JSON source order. Prefer [`Self::from_json`] when
    /// duplicate or numerically equivalent keys (such as `"1"` and `"01"`, or `"1"` and `"1.0"`)
    /// must follow JSON source order.
    pub fn from_json_value(v: &Value, kind: JsonKind) -> Result<Self, ColormapError> {
        match v {
            Value::Object(obj) => {
                check_entry_count(obj.len())?;
                parse_object_entries(obj.iter().map(|(k, v)| (k.as_str(), v)), kind)
            }
            Value::Array(arr) => {
                check_entry_count(arr.len())?;
                parse_interval_array(arr)
            }
            _ => Err(ColormapError::new(
                ColormapErrorKind::InvalidJson,
                BAD_CONTAINER_MSG,
            )),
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
