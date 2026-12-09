//! Fuzz `ColorFormula::apply_buffer_in_place` against per-pixel `ColorFormula::apply_rgb`.
//!
//! For arbitrary formulas, buffers, and strides (including lengths that are not a multiple of
//! the stride), the buffer path must equal `apply_rgb` element-wise on every complete pixel,
//! skip `stride == 4` pixels with alpha `0`, and leave every other byte untouched.

#![no_main]

use arbitrary::Arbitrary;
use cmaps::ColorFormula;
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
struct Input {
    formula: Formula,
    stride: u8,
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
    let Ok(formula) = ColorFormula::parse(&text) else {
        return;
    };
    // Strides 0..=8 cover the no-op, RGB, RGBA, and padded cases.
    let stride = usize::from(input.stride % 9);
    let mut got = input.buf.clone();
    formula.apply_buffer_in_place(&mut got, stride);

    let mut want = input.buf;
    if stride >= 3 {
        for px in want.chunks_exact_mut(stride) {
            if stride == 4 && px[3] == 0 {
                continue;
            }
            let (r, g, b) = formula.apply_rgb(px[0], px[1], px[2]);
            px[..3].copy_from_slice(&[r, g, b]);
        }
    }
    assert_eq!(got, want, "formula {text:?}, stride {stride}");
});
