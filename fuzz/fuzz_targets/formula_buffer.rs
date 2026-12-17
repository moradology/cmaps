//! Fuzz `ColorFormula::apply_rgb` / `apply_rgba` against per-pixel `ColorFormula::apply`.
//!
//! For arbitrary formulas and buffers (including lengths that are not a whole number of
//! pixels), the slice paths must equal `apply` on every complete pixel, leave alpha alone,
//! skip alpha-`0` pixels exactly when asked to, and leave the trailing partial pixel to the
//! caller. A formula's single-pass form, when it has one, must agree with `apply`.

#![no_main]

use arbitrary::Arbitrary;
use cmaps::{ColorFormula, Transparent};
use libfuzzer_sys::fuzz_target;

#[derive(Debug, Arbitrary)]
enum Op {
    Gamma {
        channels: u8,
        value: f32,
    },
    Sigmoidal {
        channels: u8,
        contrast: f32,
        bias: f32,
    },
    Saturation(f32),
}

#[derive(Debug, Arbitrary)]
enum Formula {
    /// Structured ops rendered to a formula string (most inputs parse).
    Ops(Vec<Op>),
    /// Raw text straight into the parser.
    Raw(String),
}

#[derive(Debug, Arbitrary)]
enum Layout {
    Rgb,
    Rgba(bool),
}

#[derive(Debug, Arbitrary)]
struct Input {
    formula: Formula,
    layout: Layout,
    buf: Vec<u8>,
}

fn channels(bits: u8) -> &'static str {
    ["R", "G", "B", "RG", "RB", "GB", "RGB", "rgb"][usize::from(bits % 8)]
}

fn render(ops: &[Op]) -> String {
    ops.iter()
        .take(40)
        .map(|op| match *op {
            Op::Gamma { channels: c, value } => format!("Gamma {} {value}", channels(c)),
            Op::Sigmoidal {
                channels: c,
                contrast,
                bias,
            } => format!("Sigmoidal {} {contrast} {bias}", channels(c)),
            Op::Saturation(s) => format!("Saturation {s}"),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fuzz_target!(|input: Input| {
    let text = match &input.formula {
        Formula::Ops(ops) => render(ops),
        Formula::Raw(s) => s.clone(),
    };
    let Ok(formula) = text.parse::<ColorFormula>() else {
        return;
    };

    // A LUT-only single pass is exactly the three tables.
    if let Some(pass) = formula.as_single_pass()
        && pass.saturation.is_none()
    {
        for v in 0..=255u8 {
            let want = pass.luts.map_or([v; 3], |[r, g, b]| {
                [r[usize::from(v)], g[usize::from(v)], b[usize::from(v)]]
            });
            assert_eq!(formula.apply([v; 3]), want, "single pass of {text:?}");
        }
    }

    let mut got = input.buf.clone();
    let mut want = input.buf;
    match input.layout {
        Layout::Rgb => {
            formula.apply_rgb(got.as_chunks_mut::<3>().0);
            for px in want.as_chunks_mut::<3>().0 {
                *px = formula.apply(*px);
            }
        }
        Layout::Rgba(skip) => {
            let transparent = if skip {
                Transparent::Skip
            } else {
                Transparent::Process
            };
            formula.apply_rgba(got.as_chunks_mut::<4>().0, transparent);
            for px in want.as_chunks_mut::<4>().0 {
                if skip && px[3] == 0 {
                    continue;
                }
                let [r, g, b] = formula.apply([px[0], px[1], px[2]]);
                px[..3].copy_from_slice(&[r, g, b]);
            }
        }
    }
    assert_eq!(got, want, "formula {text:?}, layout {:?}", input.layout);
});
