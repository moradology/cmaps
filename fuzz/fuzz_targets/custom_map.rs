//! Fuzz `CustomColormap`: JSON parsing under the size caps, extreme / exact / duplicate /
//! unsorted / non-finite stops, overlapping intervals, and sRGB vs OKLab interpolation.
//!
//! Invariants: no panic; linear weights stay in `[0, 1]` (every output channel lies between the
//! enclosing stops' channels); monotone ramps give monotone output; and a black-to-white ramp
//! agrees with an f64 reference weight to within one byte.

#![no_main]

use arbitrary::Arbitrary;
use cmaps::{ColormapSpace, CustomColormap, ParseColormapErrorKind};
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

/// A stop key: arbitrary bits plus the edge cases worth hitting often.
#[derive(Debug, Arbitrary)]
enum Key {
    Raw(f32),
    Max,
    NegMax,
    Extreme,
    NegExtreme,
    Small(i8),
    NonFinite(u8),
}

impl Key {
    fn value(&self) -> f32 {
        match *self {
            Key::Raw(v) => v,
            Key::Max => f32::MAX,
            Key::NegMax => -f32::MAX,
            Key::Extreme => 3e38,
            Key::NegExtreme => -3e38,
            Key::Small(v) => f32::from(v),
            Key::NonFinite(k) => [f32::NAN, f32::INFINITY, f32::NEG_INFINITY][usize::from(k % 3)],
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
    /// Raw JSON text through every parser entry point.
    Json {
        text: String,
        rescale_explicit: bool,
        linear: bool,
        space: Space,
        probes: Vec<f32>,
        range: (f32, f32),
    },
    /// Structured linear ramp through the validated constructor.
    Ramp {
        stops: Vec<(Key, [u8; 4])>,
        space: Space,
        probes: Vec<Probe>,
    },
    /// Hand-built `Linear` with an arbitrary (possibly mismatched) OKLab cache.
    HandBuilt {
        stops: Vec<(Key, [u8; 4])>,
        cache: Option<Vec<[f32; 3]>>,
        probes: Vec<f32>,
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
            rescale_explicit,
            linear,
            space,
            probes,
            range,
        } => fuzz_json(&text, rescale_explicit, linear, &space, &probes, range),
        Input::Ramp {
            stops,
            space,
            probes,
        } => fuzz_ramp(&stops, &space, &probes),
        Input::HandBuilt {
            stops,
            cache,
            probes,
        } => {
            let cmap = CustomColormap::Linear {
                stops: stops.iter().map(|(k, c)| (k.value(), *c)).collect(),
                direct_lookup: true,
                oklab: cache.map(Vec::into_boxed_slice),
            };
            for &v in &probes {
                let _ = cmap.lookup(v, 0.0, 1.0);
                let _ = cmap.lookup_range(v, -1.0, 1.0);
            }
        }
        Input::Gray { lo, hi, probes } => fuzz_gray(lo.value(), hi.value(), &probes),
        Input::Intervals { intervals, probes } => {
            let cmap = CustomColormap::Intervals {
                intervals: intervals
                    .iter()
                    .map(|(lo, hi, c)| (lo.value(), hi.value(), *c))
                    .collect(),
                direct_lookup: true,
            };
            for p in &probes {
                let v = p.value();
                let got = cmap.lookup(v, 0.0, 1.0);
                // Last matching half-open interval wins; no match is transparent.
                let want = intervals
                    .iter()
                    .rev()
                    .map(|(lo, hi, c)| (lo.value(), hi.value(), *c))
                    .find(|&(lo, hi, _)| {
                        f64::from(v) >= f64::from(lo) && f64::from(v) < f64::from(hi)
                    })
                    .map_or([0; 4], |(_, _, c)| c);
                assert_eq!(got, want, "interval lookup at {v}");
            }
        }
    }
}

fn fuzz_json(
    text: &str,
    rescale_explicit: bool,
    linear: bool,
    space: &Space,
    probes: &[f32],
    (min, max): (f32, f32),
) {
    let parsed = CustomColormap::parse_opt(text, rescale_explicit, linear);
    // Every string entry point agrees on the size cap.
    if text.len() > CustomColormap::MAX_JSON_BYTES {
        let err = parsed.expect_err("oversized JSON must be rejected");
        assert_eq!(err.kind(), ParseColormapErrorKind::TooLarge);
        return;
    }
    let _ = cmaps::ColormapLut::from_json_str(text);
    // The pre-decoded path must agree with the string path.
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(text) {
        let via_value = CustomColormap::from_json_value(&val, rescale_explicit, linear);
        assert_eq!(via_value.is_ok(), parsed.is_ok());
    }
    let Ok(Some(cmap)) = parsed else { return };
    match &cmap {
        CustomColormap::Discrete { extra, .. } => {
            assert!(extra.len() <= CustomColormap::MAX_ENTRIES)
        }
        CustomColormap::Linear { stops, .. } => {
            assert!(!stops.is_empty() && stops.len() <= CustomColormap::MAX_ENTRIES);
            assert!(stops.iter().all(|(k, _)| k.is_finite()));
            assert!(
                stops.windows(2).all(|w| w[0].0 < w[1].0),
                "stops sorted and unique"
            );
        }
        CustomColormap::Intervals { intervals, .. } => {
            assert!(intervals.len() <= CustomColormap::MAX_ENTRIES)
        }
    }
    let cmap = cmap.with_space(space.into());
    let inv = if max != min { 255.0 / (max - min) } else { 0.0 };
    for &v in probes.iter().take(64) {
        let _ = cmap.lookup(v, min, inv);
        let _ = cmap.lookup_range(v, min, max);
        if let CustomColormap::Linear { stops, oklab, .. } = &cmap
            && cmap.uses_direct_lookup()
        {
            check_bracketed(
                stops,
                f64::from(v),
                cmap.lookup(v, 0.0, 1.0),
                oklab.is_none(),
            );
        }
    }
}

fn fuzz_ramp(stops: &[(Key, [u8; 4])], space: &Space, probes: &[Probe]) {
    let raw: Vec<(f32, [u8; 4])> = stops.iter().map(|(k, c)| (k.value(), *c)).collect();
    let Ok(cmap) = CustomColormap::linear_from_stops(raw.clone(), true, space.into()) else {
        // The entry cap applies to the input count (before de-duplication).
        assert!(
            raw.is_empty()
                || raw.len() > CustomColormap::MAX_ENTRIES
                || raw.iter().any(|(k, _)| !k.is_finite())
        );
        return;
    };
    let CustomColormap::Linear { stops: sorted, .. } = &cmap else {
        unreachable!("linear_from_stops builds a Linear ramp")
    };
    for p in probes.iter().take(64) {
        let v = match p {
            Probe::AtStop(n) => {
                // Exact stops return that stop's color verbatim in both spaces.
                let (k, c) = sorted[usize::from(*n) % sorted.len()];
                assert_eq!(cmap.lookup(k, 0.0, 1.0), c, "exact stop {k}");
                k
            }
            Probe::Value(k) => k.value(),
        };
        let srgb = matches!(space, Space::Srgb);
        check_bracketed(sorted, f64::from(v), cmap.lookup(v, 0.0, 1.0), srgb);
    }
}

/// The interpolation weight lies in `[0, 1]`: strictly inside the ramp, each output channel is
/// between the enclosing stops' channels. OKLab gamut mapping may leave that box for R/G/B, so
/// only alpha (always lerped linearly) is checked there.
fn check_bracketed(stops: &[(f32, [u8; 4])], x: f64, got: [u8; 4], srgb: bool) {
    if stops.len() < 2
        || x.is_nan()
        || x <= f64::from(stops[0].0)
        || x >= f64::from(stops[stops.len() - 1].0)
    {
        return;
    }
    let hi = stops.partition_point(|&(k, _)| f64::from(k) < x);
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

fn fuzz_gray(lo: f32, hi: f32, probes: &[Key]) {
    let black = [0, 0, 0, 255];
    let white = [255, 255, 255, 255];
    let Ok(cmap) = CustomColormap::linear_from_stops(
        vec![(lo, black), (hi, white)],
        true,
        ColormapSpace::Srgb,
    ) else {
        return;
    };
    // Sort out what the ramp actually is after validation (lo/hi may be swapped or equal).
    let CustomColormap::Linear { stops, .. } = &cmap else {
        unreachable!()
    };
    let mut xs: Vec<f32> = probes
        .iter()
        .map(Key::value)
        .filter(|v| !v.is_nan())
        .take(64)
        .collect();
    xs.sort_by(f32::total_cmp);
    let mut prev: Option<u8> = None;
    let increasing = stops.len() == 2 && stops[0].1 == black;
    for &x in &xs {
        let got = cmap.lookup(x, 0.0, 1.0);
        assert!(
            got[0] == got[1] && got[1] == got[2] && got[3] == 255,
            "gray ramp gave {got:?}"
        );
        if stops.len() == 2 {
            let (k0, k1) = (f64::from(stops[0].0), f64::from(stops[1].0));
            let w = ((f64::from(x) - k0) / (k1 - k0)).clamp(0.0, 1.0);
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
