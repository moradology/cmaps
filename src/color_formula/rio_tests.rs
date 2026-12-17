use super::*;
use std::path::Path;

/// Cargo packages include the original manifest but exclude `tests/`. Require the
/// recording everywhere else, including source trees without Git metadata.
fn load_rio_fixture() -> Option<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let path = root.join("tests/data/color_formula_rio.txt");
    let packaged = root.join("Cargo.toml.orig").is_file() && !root.join(".git").exists();
    match std::fs::read_to_string(&path) {
        Ok(s) => Some(s),
        Err(e) if packaged && e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => panic!("failed to read {}: {e}", path.display()),
    }
}

fn hex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

/// The formulas of one section of the recording, with their R, G and B bytes.
fn section(rio: &str, name: &str) -> Vec<(String, [Vec<u8>; 3])> {
    let mut lines = rio.lines().skip_while(|l| !l.starts_with(name)).skip(1);
    let mut out = Vec::new();
    for line in lines.by_ref() {
        let Some((formula, rest)) = line.split_once('|') else {
            break;
        };
        let mut channels = rest.split('|').map(hex);
        out.push((
            formula.to_string(),
            [
                channels.next().unwrap(),
                channels.next().unwrap(),
                channels.next().unwrap(),
            ],
        ));
    }
    out
}

#[test]
fn every_byte_goes_where_rio_tiler_puts_it() {
    let Some(rio) = load_rio_fixture() else {
        return;
    };
    let cases = section(&rio, "lut:");
    assert_eq!(cases.len(), 9);
    for (formula, [r, g, b]) in cases {
        let f = formula.parse::<ColorFormula>().unwrap();
        for i in 0..=255u8 {
            let got = f.apply([i, i, i]);
            assert_eq!(
                got,
                [r[usize::from(i)], g[usize::from(i)], b[usize::from(i)]],
                "{formula}: byte {i}"
            );
        }
    }
}

#[test]
fn saturation_lands_where_rio_tiler_puts_it() {
    let Some(rio) = load_rio_fixture() else {
        return;
    };
    let cases = section(&rio, "grid:");
    assert_eq!(cases.len(), 4);
    let levels: Vec<u8> = (0..16).map(|i| (i * 17) as u8).collect();
    for (formula, [r, g, b]) in cases {
        let f = formula.parse::<ColorFormula>().unwrap();
        let mut i = 0;
        for &red in &levels {
            for &green in &levels {
                for &blue in &levels {
                    assert_eq!(
                        f.apply([red, green, blue]),
                        [r[i], g[i], b[i]],
                        "{formula}: ({red}, {green}, {blue})"
                    );
                    i += 1;
                }
            }
        }
    }
}

#[test]
fn the_threshold_search_gives_the_exact_byte() {
    let thresholds = crate::srgb::srgb_to_linear_f64();
    let mut c = -0.01f64;
    while c < 1.02 {
        assert_eq!(lin_to_byte(c, thresholds), lin_to_byte_exact(c), "{c}");
        c += 1.0 / 99_991.0;
    }
    for k in 0..256 {
        let edge = thresholds[k];
        for c in [
            edge,
            f64::from_bits(edge.to_bits().saturating_sub(1)),
            f64::from_bits(edge.to_bits() + 1),
        ] {
            assert_eq!(
                lin_to_byte(c, thresholds),
                lin_to_byte_exact(c),
                "byte {k} at {c}"
            );
        }
    }
}

#[test]
fn sigmoidal_rejects_out_of_range_bias_and_keeps_sub_epsilon_contrast_identity() {
    assert!("Sigmoidal RGB 10 1.5".parse::<ColorFormula>().is_err());
    assert!("Sigmoidal RGB 10 -0.1".parse::<ColorFormula>().is_err());
    assert!("Sigmoidal RGB 1000 5".parse::<ColorFormula>().is_err());
    for expr in ["Sigmoidal RGB 1e-20 0.5", "Sigmoidal RGB -1e-20 0.5"] {
        let f = expr.parse::<ColorFormula>().unwrap();
        assert_eq!(
            f.apply([10, 128, 250]),
            [10, 128, 250],
            "{expr} must be identity"
        );
    }
}
