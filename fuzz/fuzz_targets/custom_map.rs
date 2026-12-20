//! Fuzz `CustomColormap`: JSON parsing under the size caps, the code constructors with
//! extreme / exact / duplicate / unsorted / non-finite keys, overlapping intervals, and sRGB
//! vs OKLab interpolation.
//!
//! Invariants: no panic; every constructed map satisfies its documented invariants (seen
//! through `view()`); string and pre-decoded JSON agree; linear weights stay in `[0, 1]`
//! (every output channel lies between the enclosing stops' channels); monotone ramps give
//! monotone output; a black-to-white ramp agrees with an f64 reference weight to within one
//! byte; discrete and interval lookups match a brute-force reference.

#![no_main]

use arbitrary::Arbitrary;
use cmaps::{
    ColormapErrorKind, ColormapSpace, ColormapView, CustomColormap, JsonKind, Rescale, Rounding,
};
use libfuzzer_sys::fuzz_target;

#[derive(Debug, Arbitrary)]
enum Space {
    Srgb,
    Oklab,
}

impl From<&Space> for ColormapSpace {
    fn from(s: &Space) -> Self {
        match s {
            Space::Srgb => ColormapSpace::Srgb,
            Space::Oklab => ColormapSpace::Oklab,
        }
    }
}

/// A key: arbitrary bits plus the edge cases worth hitting often.
#[derive(Debug, Arbitrary)]
enum Key {
    Raw(f64),
    F32(f32),
    Max,
    NegMax,
    Extreme,
    NegExtreme,
    Small(i8),
    NonFinite(u8),
}

impl Key {
    fn value(&self) -> f64 {
        match *self {
            Key::Raw(v) => v,
            Key::F32(v) => f64::from(v),
            Key::Max => f64::MAX,
            Key::NegMax => -f64::MAX,
            Key::Extreme => 3e38,
            Key::NegExtreme => -3e38,
            Key::Small(v) => f64::from(v),
            Key::NonFinite(k) => [f64::NAN, f64::INFINITY, f64::NEG_INFINITY][usize::from(k % 3)],
        }
    }
}

#[derive(Debug, Arbitrary)]
enum Probe {
    /// Exactly on stop `n` (mod stop count).
    AtStop(u8),
    Value(Key),
}

#[derive(Debug, Arbitrary)]
enum Input {
    /// Raw JSON text through both parser entry points.
    Json {
        text: String,
        linear: Option<Space>,
        probes: Vec<f64>,
        range: (f64, f64),
    },
    /// Structured linear ramp through the validated constructor.
    Ramp {
        stops: Vec<(Key, [u8; 4])>,
        space: Space,
        probes: Vec<Probe>,
    },
    /// Discrete classes, including repeated keys and keys outside `0..=255`.
    Discrete {
        entries: Vec<(i64, [u8; 4])>,
        probes: Vec<Key>,
    },
    /// Black-to-white ramp for monotonicity and f64-reference checks.
    Gray { lo: Key, hi: Key, probes: Vec<Key> },
    /// Overlapping / inverted / non-finite intervals.
    Intervals {
        intervals: Vec<(Key, Key, [u8; 4])>,
        probes: Vec<Key>,
    },
}

fuzz_target!(|input: Input| run(input));

fn run(input: Input) {
    match input {
        Input::Json {
            text,
            linear,
            probes,
            range,
        } => fuzz_json(&text, linear.as_ref(), &probes, range),
        Input::Ramp {
            stops,
            space,
            probes,
        } => fuzz_ramp(&stops, &space, &probes),
        Input::Discrete { entries, probes } => fuzz_discrete(&entries, &probes),
        Input::Gray { lo, hi, probes } => fuzz_gray(lo.value(), hi.value(), &probes),
        Input::Intervals { intervals, probes } => fuzz_intervals(&intervals, &probes),
    }
}

/// The documented invariants of every constructed map.
fn check_invariants(cmap: &CustomColormap) {
    match cmap.view() {
        ColormapView::Discrete { sparse, .. } => {
            assert!(sparse.len() <= CustomColormap::MAX_ENTRIES);
            assert!(
                sparse.iter().all(|(k, _)| !(0..=255).contains(&k)),
                "byte keys are dense"
            );
            assert_eq!(cmap.as_byte_lut().is_some(), sparse.is_empty());
        }
        ColormapView::Linear { stops, .. } => {
            assert!(!stops.is_empty() && stops.len() <= CustomColormap::MAX_ENTRIES);
            assert!(stops.iter().all(|(k, _)| k.is_finite()));
            assert!(
                stops.windows(2).all(|w| w[0].0 < w[1].0),
                "stops sorted and unique"
            );
            assert!(cmap.as_byte_lut().is_none());
        }
        ColormapView::Intervals(spans) => {
            assert!(!spans.is_empty() && spans.len() <= CustomColormap::MAX_ENTRIES);
            assert!(spans.iter().all(|(lo, hi, _)| lo < hi));
            assert!(cmap.as_byte_lut().is_none());
        }
        _ => unreachable!("no other kinds yet"),
    }
}

fn fuzz_json(text: &str, linear: Option<&Space>, probes: &[f64], (min, max): (f64, f64)) {
    let kind = linear.map_or(JsonKind::Discrete, |s| JsonKind::Linear(s.into()));
    let parsed = CustomColormap::from_json(text, kind);
    if text.len() > CustomColormap::MAX_JSON_BYTES {
        let err = parsed.expect_err("oversized JSON must be rejected");
        assert_eq!(err.kind(), ColormapErrorKind::TooLarge);
        return;
    }
    // `from_json` walks keys in source order and counts entries before deduplicating, whereas
    // `from_json_value` iterates a deduplicated `serde_json::Map` (BTreeMap without
    // `preserve_order`), so the two can legitimately differ on duplicate/equivalent keys or
    // >MAX_ENTRIES duplicate keys.
    match serde_json::from_str::<serde_json::Value>(text) {
        Ok(val) => {
            let from_val = CustomColormap::from_json_value(&val, kind);
            if let (Ok(a), Ok(b)) = (&parsed, &from_val)
                && let Some(obj) = val.as_object()
            {
                let unique_num_keys = obj.keys().all(|k| {
                    obj.keys()
                        .filter(|other| other.parse::<f64>().ok() == k.parse::<f64>().ok())
                        .count()
                        == 1
                });
                if unique_num_keys && obj.len() <= CustomColormap::MAX_ENTRIES {
                    assert_eq!(a, b);
                }
            }
        }
        Err(_) => {
            let is_array = text
                .trim_start_matches([' ', '\t', '\r', '\n'])
                .starts_with('[');
            match &parsed {
                Ok(cmap) => {
                    // Only interval arrays accept Python/TiTiler `±Infinity` / `±1e999`.
                    assert!(is_array && matches!(cmap.view(), ColormapView::Intervals(_)));
                }
                Err(err) if is_array => assert!(matches!(
                    err.kind(),
                    ColormapErrorKind::InvalidJson
                        | ColormapErrorKind::InvalidEntry
                        | ColormapErrorKind::TooManyEntries
                )),
                Err(err) => assert!(matches!(
                    err.kind(),
                    ColormapErrorKind::InvalidJson | ColormapErrorKind::TooManyEntries
                )),
            }
        }
    }
    let Ok(cmap) = parsed else { return };
    check_invariants(&cmap);
    let rescale = Rescale::new(min, max);
    for &v in probes.iter().take(64) {
        let _ = cmap.color_at(rescale.to_byte(v));
        let _ = cmap.color_at(f64::from(rescale.to_index(v)));
        for rounding in [Rounding::Nearest, Rounding::Truncate, Rounding::TruncateF32] {
            let rescale = rescale.with_rounding(rounding);
            let rescaled = cmap.color_at_rescaled(v, rescale);
            let via_scalar = match cmap.view() {
                _ if v.is_nan() => [0; 4],
                ColormapView::Linear { .. } | ColormapView::Intervals(_)
                    if rounding == Rounding::Nearest =>
                {
                    cmap.color_at(rescale.to_byte(v))
                }
                _ => cmap.color_at(f64::from(rescale.to_index(v))),
            };
            assert_eq!(rescaled, via_scalar);
        }
        let byte = rescale.to_byte(v);
        assert!(byte.is_nan() || (0.0..=255.0).contains(&byte));
        if let ColormapView::Linear { stops, space } = cmap.view() {
            check_bracketed(stops, v, cmap.color_at(v), space == ColormapSpace::Srgb);
        }
    }
}

fn fuzz_ramp(stops: &[(Key, [u8; 4])], space: &Space, probes: &[Probe]) {
    let raw: Vec<(f64, [u8; 4])> = stops.iter().map(|(k, c)| (k.value(), *c)).collect();
    let cmap = match CustomColormap::linear(raw.iter().copied(), space.into()) {
        Ok(cmap) => cmap,
        Err(err) => {
            // The entry cap applies to the input count (before de-duplication).
            let want = if raw.is_empty() {
                ColormapErrorKind::Empty
            } else if raw.len() > CustomColormap::MAX_ENTRIES {
                ColormapErrorKind::TooManyEntries
            } else {
                assert!(raw.iter().any(|(k, _)| !k.is_finite()));
                ColormapErrorKind::InvalidEntry
            };
            assert_eq!(err.kind(), want);
            return;
        }
    };
    check_invariants(&cmap);
    let ColormapView::Linear { stops: sorted, .. } = cmap.view() else {
        unreachable!("linear() builds a linear ramp")
    };
    for p in probes.iter().take(64) {
        let v = match p {
            Probe::AtStop(n) => {
                // Exact stops return that stop's color verbatim in both spaces.
                let (k, c) = sorted[usize::from(*n) % sorted.len()];
                assert_eq!(cmap.color_at(k), c, "exact stop {k}");
                k
            }
            Probe::Value(k) => k.value(),
        };
        let srgb = matches!(space, Space::Srgb);
        check_bracketed(sorted, v, cmap.color_at(v), srgb);
    }
}

/// The interpolation weight lies in `[0, 1]`: strictly inside the ramp, each output channel is
/// between the enclosing stops' channels. OKLab gamut mapping may leave that box for R/G/B, so
/// only alpha (always lerped linearly) is checked there.
fn check_bracketed(stops: &[(f64, [u8; 4])], x: f64, got: [u8; 4], srgb: bool) {
    if stops.len() < 2 || x.is_nan() || x <= stops[0].0 || x >= stops[stops.len() - 1].0 {
        return;
    }
    let hi = stops.partition_point(|&(k, _)| k < x);
    let (c0, c1) = (stops[hi - 1].1, stops[hi].1);
    let channels = if srgb { 0..4 } else { 3..4 };
    for ch in channels {
        let (a, b) = (c0[ch].min(c1[ch]), c0[ch].max(c1[ch]));
        assert!(
            (a..=b).contains(&got[ch]),
            "channel {ch} of {got:?} outside [{c0:?}, {c1:?}] at {x}"
        );
    }
}

fn fuzz_discrete(entries: &[(i64, [u8; 4])], probes: &[Key]) {
    let Ok(cmap) = CustomColormap::discrete(entries.iter().copied()) else {
        assert!(entries.is_empty() || entries.len() > CustomColormap::MAX_ENTRIES);
        return;
    };
    check_invariants(&cmap);
    let reference = |v: f64| -> [u8; 4] {
        const LIMIT: f64 = 9_223_372_036_854_775_808.0;
        if !(-LIMIT..LIMIT).contains(&v) || v.fract() != 0.0 {
            return [0; 4];
        }
        entries
            .iter()
            .rev()
            .find(|(k, _)| *k == v as i64)
            .map_or([0; 4], |(_, c)| *c)
    };
    let keys = entries.iter().map(|(k, _)| *k as f64).take(64);
    for v in keys.chain(probes.iter().take(64).map(Key::value)) {
        assert_eq!(cmap.color_at(v), reference(v), "discrete lookup at {v}");
    }
}

fn fuzz_intervals(intervals: &[(Key, Key, [u8; 4])], probes: &[Key]) {
    let spans: Vec<(f64, f64, [u8; 4])> = intervals
        .iter()
        .map(|(lo, hi, c)| (lo.value(), hi.value(), *c))
        .collect();
    let Ok(cmap) = CustomColormap::intervals(spans.iter().copied()) else {
        assert!(
            spans.is_empty()
                || spans.len() > CustomColormap::MAX_ENTRIES
                || spans.iter().any(|(lo, hi, _)| !(lo < hi))
        );
        return;
    };
    check_invariants(&cmap);
    for p in probes.iter().take(64) {
        let v = p.value();
        // Last matching half-open interval wins; no match is transparent.
        let want = spans
            .iter()
            .rev()
            .find(|&&(lo, hi, _)| v >= lo && v < hi)
            .map_or([0; 4], |&(_, _, c)| c);
        assert_eq!(cmap.color_at(v), want, "interval lookup at {v}");
    }
}

fn fuzz_gray(lo: f64, hi: f64, probes: &[Key]) {
    let black = [0, 0, 0, 255];
    let white = [255, 255, 255, 255];
    let Ok(cmap) = CustomColormap::linear([(lo, black), (hi, white)], ColormapSpace::Srgb) else {
        return;
    };
    // Sort out what the ramp actually is after validation (lo/hi may be swapped or equal).
    let ColormapView::Linear { stops, .. } = cmap.view() else {
        unreachable!()
    };
    let mut xs: Vec<f64> = probes
        .iter()
        .map(Key::value)
        .filter(|v| !v.is_nan())
        .take(64)
        .collect();
    xs.sort_by(f64::total_cmp);
    let mut prev: Option<u8> = None;
    let increasing = stops.len() == 2 && stops[0].1 == black;
    for &x in &xs {
        let got = cmap.color_at(x);
        assert!(
            got[0] == got[1] && got[1] == got[2] && got[3] == 255,
            "gray ramp gave {got:?}"
        );
        if stops.len() == 2 {
            let (k0, k1) = (stops[0].0, stops[1].0);
            // Halving a subnormal span can collapse distinct stops to zero.
            // Scale only when subtracting the endpoints would overflow.
            let w = if x <= k0 {
                0.0
            } else if x >= k1 {
                1.0
            } else if (k1 - k0).is_finite() {
                (x - k0) / (k1 - k0)
            } else {
                (x / 2.0 - k0 / 2.0) / (k1 / 2.0 - k0 / 2.0)
            };
            let w = if increasing { w } else { 1.0 - w };
            let want = (w * 255.0).round();
            assert!(
                (f64::from(got[0]) - want).abs() <= 1.0,
                "f64 reference {want} vs {} at {x} on [{k0}, {k1}]",
                got[0]
            );
            // Monotone ramp => monotone output.
            if let Some(p) = prev {
                if increasing {
                    assert!(got[0] >= p, "non-monotone at {x}");
                } else {
                    assert!(got[0] <= p, "non-monotone at {x}");
                }
            }
        }
        prev = Some(got[0]);
    }
}
