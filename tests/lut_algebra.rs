//! LUT algebra: `ColormapLut::{map, reversed, graded}` parity and edge cases.
#![cfg(feature = "catalog")]

use cmaps::{ColorFormula, ColormapLut, ColormapName, Transparent};

fn formulas() -> Vec<(&'static str, ColorFormula)> {
    [
        ("gamma", "Gamma RGB 1.7"),
        ("sigmoidal", "Sigmoidal RGB 10 0.35"),
        ("saturation", "Saturation 1.4"),
        (
            "combined",
            "Gamma G 0.8 Gamma B 1.2 Sigmoidal RGB 8 0.5 Saturation 1.2",
        ),
        ("identity", "Gamma RGB 1.0"),
    ]
    .into_iter()
    .map(|(n, s)| (n, s.parse::<ColorFormula>().unwrap()))
    .collect()
}

/// Reference path: colormap an index raster, then grade with `Skip`.
fn baseline(lut: &ColormapLut, f: &ColorFormula, src: &[u8]) -> Vec<[u8; 4]> {
    let mut out = vec![[0u8; 4]; src.len()];
    lut.apply_u8_to_rgba(src, &mut out);
    f.apply_rgba(&mut out, Transparent::Skip);
    out
}

fn all_bytes() -> Vec<u8> {
    (0..=255u8).collect()
}

/// Same, but with entries 0..8 made transparent and 8..16 semi-transparent.
fn with_alpha(lut: &ColormapLut) -> ColormapLut {
    let mut i = 0usize;
    lut.map(|[r, g, b, a]| {
        let a = match i {
            0..8 => 0,
            8..16 => 100,
            _ => a,
        };
        i += 1;
        [r, g, b, a]
    })
}

#[test]
fn graded_parity_all_colormaps_all_entries_all_formulas() {
    let src = all_bytes();
    let fs = formulas();
    let (mut cmaps, mut checked) = (0usize, 0usize);
    for &name in ColormapName::ALL {
        let lut = name.lut();
        cmaps += 1;
        for (fname, f) in &fs {
            let mut fused = vec![[0u8; 4]; 256];
            lut.graded(f).apply_u8_to_rgba(&src, &mut fused);
            let want = baseline(lut, f, &src);
            assert_eq!(fused, want, "{} x {fname}", name.as_str());
            checked += 256;
        }
    }
    println!(
        "parity: {cmaps} colormaps x {} formulas x 256 = {checked} entries",
        fs.len()
    );
}

#[test]
fn graded_parity_with_transparent_and_semitransparent_entries() {
    let src = all_bytes();
    for &name in ColormapName::ALL {
        let lut = with_alpha(name.lut());
        for (fname, f) in &formulas() {
            let mut fused = vec![[0u8; 4]; 256];
            let g = lut.graded(f);
            g.apply_u8_to_rgba(&src, &mut fused);
            assert_eq!(
                fused,
                baseline(&lut, f, &src),
                "{} x {fname}",
                name.as_str()
            );
            // alpha-0 entries are untouched, alpha never changes
            for i in 0..256 {
                assert_eq!(g.rgba_at(i as u8)[3], lut.rgba_at(i as u8)[3]);
                if i < 8 {
                    assert_eq!(g.rgba_at(i as u8), lut.rgba_at(i as u8));
                }
            }
        }
    }
}

#[test]
fn identity_formula_is_noop() {
    let f = "Gamma RGB 1.0".parse::<ColorFormula>().unwrap();
    for &name in ColormapName::ALL {
        assert_eq!(name.lut().graded(&f), *name.lut(), "{}", name.as_str());
    }
    assert_eq!(
        ColormapName::Viridis.lut().graded(&ColorFormula::default()),
        *ColormapName::Viridis.lut()
    );
}

/// `reversed()` is an exact index flip. Built-in `*_r` tables are not always the exact flip of
/// the base table: matplotlib builds `_r` from the source data and re-quantizes, giving +-1/+-2
/// rounding noise on continuous maps and a differently padded tail on qualitative (listed) maps.
#[test]
fn reversed_vs_builtin_r_colormaps() {
    const QUALITATIVE: &[&str] = &[
        "pastel1_r",
        "set1_r",
        "set3_r",
        "tab10_r",
        "tab20_r",
        "tab20b_r",
        "tab20c_r",
        "paired_r",
    ];
    let (mut pairs, mut exact, mut off_by_le2, mut qual) = (0, 0, 0, 0);
    for &name in ColormapName::CATALOG {
        let Some(base) = name.as_str().strip_suffix("_r") else {
            continue;
        };
        let rev = base.parse::<ColormapName>().unwrap().lut().reversed();
        pairs += 1;
        let (mut n_diff, mut max_d) = (0, 0i32);
        for i in 0..=255u8 {
            let (x, y) = (rev.rgba_at(i), name.lut().rgba_at(i));
            let d = (0..4)
                .map(|k| (i32::from(x[k]) - i32::from(y[k])).abs())
                .max()
                .unwrap();
            if d > 0 {
                n_diff += 1;
                max_d = max_d.max(d);
            }
        }
        if n_diff == 0 {
            exact += 1;
        } else if QUALITATIVE.contains(&name.as_str()) {
            qual += 1;
            assert!(n_diff <= 4, "{}: {n_diff} entries differ", name.as_str());
        } else {
            off_by_le2 += 1;
            assert!(max_d <= 2, "{}: max channel diff {max_d}", name.as_str());
        }
    }
    println!(
        "reversed vs *_r: {pairs} pairs: {exact} exact, {off_by_le2} within +-2, {qual} qualitative tail differences"
    );
    assert_eq!(pairs, exact + off_by_le2 + qual);
    assert!(exact >= 40);
}

#[test]
fn reversed_is_involution_and_preserves_alpha() {
    let lut = with_alpha(ColormapName::Magma.lut());
    let r = lut.reversed();
    assert_eq!(r.reversed(), lut);
    for i in 0..=255u8 {
        assert_eq!(r.rgba_at(i), lut.rgba_at(255 - i));
    }
    assert_eq!(r.rgba_at(255)[3], 0);
    assert_eq!(r.rgb_at(3), lut.rgb_at(252));
}

#[test]
fn chaining_reversed_graded_graded() {
    let (f1, f2) = (
        "Gamma RGB 1.5".parse::<ColorFormula>().unwrap(),
        "Sigmoidal RGB 6 0.4 Saturation 1.3"
            .parse::<ColorFormula>()
            .unwrap(),
    );
    let src = all_bytes();
    for &name in ColormapName::ALL {
        let lut = with_alpha(name.lut());
        let chained = lut.reversed().graded(&f1).graded(&f2);
        // reference: reverse, then apply each formula in turn on pixels
        let rev = lut.reversed();
        let mut want = vec![[0u8; 4]; 256];
        rev.apply_u8_to_rgba(&src, &mut want);
        f1.apply_rgba(&mut want, Transparent::Skip);
        f2.apply_rgba(&mut want, Transparent::Skip);
        let mut got = vec![[0u8; 4]; 256];
        chained.apply_u8_to_rgba(&src, &mut got);
        assert_eq!(got, want, "{}", name.as_str());
        // grading commutes with reversal (per-entry op)
        assert_eq!(
            chained,
            lut.graded(&f1).graded(&f2).reversed(),
            "{}",
            name.as_str()
        );
    }
}

#[test]
fn map_visits_in_index_order_and_keeps_views_consistent() {
    let mut seen = Vec::new();
    let lut = ColormapName::Viridis.lut().map(|p| {
        seen.push(p);
        [p[2], p[1], p[0], 7]
    });
    assert_eq!(seen, ColormapName::Viridis.lut().rgba_table().to_vec());
    for i in 0..=255u8 {
        let [r, g, b, a] = lut.rgba_at(i);
        assert_eq!(a, 7);
        assert_eq!(lut.rgb_at(i), [r, g, b]);
        assert_eq!(lut.rgba_table()[i as usize], [r, g, b, a]);
    }
}
