use super::*;

const BLACK: [u8; 4] = [0, 0, 0, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];

fn gray_ramp(lo: f64, hi: f64) -> CustomColormap {
    CustomColormap::linear([(lo, BLACK), (hi, WHITE)], ColormapSpace::Srgb).unwrap()
}

#[test]
fn discrete_routes_byte_keys_to_the_dense_table_and_others_to_sparse() {
    let cmap = CustomColormap::discrete([
        (5, [1, 2, 3, 255]),
        (-5, [4, 5, 6, 255]),
        (256, [7, 8, 9, 255]),
        (5, [10, 11, 12, 255]), // a repeated key: last wins
    ])
    .unwrap();
    assert_eq!(cmap.color_at(5.0), [10, 11, 12, 255]);
    assert_eq!(cmap.color_at(-5.0), [4, 5, 6, 255]);
    assert_eq!(cmap.color_at(256.0), [7, 8, 9, 255]);
    assert_eq!(cmap.color_at(6.0), [0; 4], "unset key");
    for odd in [
        5.5,
        f64::NAN,
        f64::INFINITY,
        -f64::INFINITY,
        9.3e18,
        -9.3e18,
    ] {
        assert_eq!(cmap.color_at(odd), [0; 4], "{odd}");
    }
    let ColormapView::Discrete { dense, sparse } = cmap.view() else {
        panic!("discrete view")
    };
    assert_eq!(dense.rgba_at(5), [10, 11, 12, 255]);
    assert_eq!(sparse.len(), 2);
    let mut entries = sparse.into_iter().collect::<Vec<_>>();
    entries.sort_unstable();
    assert_eq!(entries, [(-5, [4, 5, 6, 255]), (256, [7, 8, 9, 255])]);
    assert!((&sparse).into_iter().eq(sparse.iter()));
    assert!(!sparse.is_empty() && sparse.iter().len() == 2);
    assert!(sparse.iter().all(|(k, _)| !(0..=255).contains(&k)));
    assert_eq!(sparse.get(-5), Some([4, 5, 6, 255]));
    assert_eq!(sparse.get(256), Some([7, 8, 9, 255]));
    assert_eq!((sparse.get(5), sparse.get(7)), (None, None));
    assert!(cmap.as_byte_lut().is_none(), "sparse keys present");

    let bytes = CustomColormap::discrete([(0, BLACK), (255, WHITE)]).unwrap();
    let lut = bytes.as_byte_lut().unwrap();
    assert_eq!(
        (lut.rgba_at(0), lut.rgba_at(255), lut.rgba_at(1)),
        (BLACK, WHITE, [0; 4])
    );
}

#[test]
fn color_at_i64_is_exact_at_extremes_and_past_2_pow_53() {
    let p53 = 1i64 << 53;
    let cmap = CustomColormap::discrete([
        (i64::MIN, [1; 4]),
        (p53, [2; 4]),
        (p53 + 1, [3; 4]),
        (i64::MAX, [4; 4]),
    ])
    .unwrap();
    assert_eq!(cmap.color_at_i64(i64::MIN), [1; 4]);
    assert_eq!(cmap.color_at_i64(p53), [2; 4]);
    assert_eq!(cmap.color_at_i64(p53 + 1), [3; 4]);
    assert_eq!(cmap.color_at_i64(i64::MAX), [4; 4]);
    assert_eq!(cmap.color_at_i64(i64::MAX - 1), [0; 4]);
    // The f64 cast cannot tell 2^53 + 1 from 2^53.
    assert_eq!(cmap.color_at((p53 + 1) as f64), [2; 4]);
    // Linear and interval variants delegate.
    let ramp = gray_ramp(0.0, 255.0);
    assert_eq!(ramp.color_at_i64(i64::MAX), WHITE);
    assert_eq!(ramp.color_at_i64(i64::MIN), BLACK);
    let spans = CustomColormap::intervals([(0.0, 9_223_372_036_854_775_808.0, WHITE)]).unwrap();
    assert_eq!(spans.color_at_i64(i64::MAX), WHITE);
    assert_eq!(spans.color_at_i64(i64::MIN), [0; 4]);
}

#[test]
fn extreme_i64_keys_are_exact() {
    let cmap = CustomColormap::discrete([(i64::MIN, [1; 4]), (i64::MAX, [2; 4])]).unwrap();
    assert_eq!(cmap.color_at(i64::MIN as f64), [1; 4]);
    // 2^63 is not i64::MAX (which f64 cannot represent); it has no class.
    assert_eq!(cmap.color_at(9_223_372_036_854_775_808.0), [0; 4]);
}

#[test]
fn from_rgba_palette_is_unbounded_and_keyed_by_position() {
    let entries: Vec<[u8; 4]> = (0..300u16).map(|i| [i as u8, 1, 2, 255]).collect();
    let cmap = CustomColormap::from_rgba_palette(&entries);
    assert_eq!(cmap.color_at(7.0), [7, 1, 2, 255]);
    assert_eq!(cmap.color_at(299.0), [43, 1, 2, 255]);
    let ColormapView::Discrete { sparse, .. } = cmap.view() else {
        panic!("discrete view")
    };
    assert!(sparse.iter().all(|(k, _)| (256..300).contains(&k)) && sparse.len() == 44);

    let big = vec![[9; 4]; 65536];
    assert_eq!(
        CustomColormap::from_rgba_palette(&big).color_at(65535.0),
        [9; 4]
    );
    let empty = CustomColormap::from_rgba_palette(&[]);
    assert_eq!(empty.color_at(0.0), [0; 4]);
    assert!(empty.as_byte_lut().is_some());
}

#[test]
fn linear_sorts_dedups_and_returns_exact_colors_at_stops() {
    for space in [ColormapSpace::Srgb, ColormapSpace::Oklab] {
        let ramp = CustomColormap::linear(
            [
                (10.0, [255, 0, 0, 255]),
                (-5.0, [0, 0, 255, 255]),
                (3.5, [9, 9, 9, 9]),
                (3.5, [0, 255, 0, 128]), // a repeated key: last wins
            ],
            space,
        )
        .unwrap();
        let ColormapView::Linear { stops, space: got } = ramp.view() else {
            panic!("linear view")
        };
        assert_eq!(got, space);
        assert_eq!(
            stops.iter().map(|s| s.0).collect::<Vec<_>>(),
            [-5.0, 3.5, 10.0]
        );
        assert_eq!(ramp.color_at(-5.0), [0, 0, 255, 255], "{space}");
        assert_eq!(ramp.color_at(3.5), [0, 255, 0, 128], "{space}");
        assert_eq!(ramp.color_at(10.0), [255, 0, 0, 255], "{space}");
        assert_eq!(ramp.color_at(-1e9), [0, 0, 255, 255], "clamped low");
        assert_eq!(ramp.color_at(1e9), [255, 0, 0, 255], "clamped high");
        assert_eq!(
            ramp.color_at(f64::NAN),
            [0; 4],
            "{space}: NaN is transparent"
        );
        let mut out = [[1u8; 4]];
        ramp.apply_f32(&[f32::NAN], &mut out);
        assert_eq!(out, [[0; 4]], "{space}: apply_f32 NaN");
    }
}

#[test]
fn srgb_rounds_once_at_the_midpoint() {
    let ramp = gray_ramp(0.0, 1.0);
    assert_eq!(ramp.color_at(0.5_f64.next_down()), [127, 127, 127, 255]);
    assert_eq!(ramp.color_at(0.5), [128, 128, 128, 255]);
}

#[test]
fn linear_midpoints_survive_extreme_finite_stops() {
    let ramp = gray_ramp(-3e38, 3e38);
    assert_eq!(ramp.color_at(0.0), [128, 128, 128, 255]);
    let ramp = gray_ramp(-f64::MAX, f64::MAX);
    assert_eq!(ramp.color_at(0.0), [128, 128, 128, 255]);
    assert_eq!(ramp.color_at(-f64::MAX / 2.0), [64, 64, 64, 255]);
    assert_eq!(ramp.color_at(-f64::MAX), BLACK);
    assert_eq!(ramp.color_at(f64::MAX), WHITE);
    assert_eq!(ramp.color_at(f64::NEG_INFINITY), BLACK);
    assert_eq!(ramp.color_at(f64::INFINITY), WHITE);

    let oklab =
        CustomColormap::linear([(-3e38, BLACK), (3e38, WHITE)], ColormapSpace::Oklab).unwrap();
    let mid = oklab.color_at(0.0);
    assert!(mid[0] > 64 && mid[0] < 192, "oklab midpoint {mid:?}");
}

#[test]
fn linear_keys_keep_integer_precision_above_2_pow_24() {
    // f32 keys could not tell these apart.
    let ramp = gray_ramp(16_777_216.0, 16_777_218.0);
    assert_eq!(ramp.color_at(16_777_217.0), [128, 128, 128, 255]);
}

#[test]
fn oklab_ramp_blends_the_stops_in_oklab() {
    let (c0, c1) = ([0, 0, 255, 255], [255, 255, 0, 255]);
    let ok = CustomColormap::linear([(0.0, c0), (10.0, c1)], ColormapSpace::Oklab).unwrap();
    let (p, q) = (
        crate::oklab::srgb_to_oklab([0, 0, 255]),
        crate::oklab::srgb_to_oklab([255, 255, 0]),
    );
    let expect = crate::oklab::oklab_to_srgb(std::array::from_fn(|k| p[k] + 0.5 * (q[k] - p[k])));
    assert_eq!(ok.color_at(5.0)[..3], expect);
    let srgb = CustomColormap::linear([(0.0, c0), (10.0, c1)], ColormapSpace::Srgb).unwrap();
    assert_ne!(ok.color_at(5.0), srgb.color_at(5.0));
    assert_ne!(ok, srgb);
    // A lone stop keeps the requested space and never blends.
    let one = CustomColormap::linear([(1.0, [9; 4])], ColormapSpace::Oklab).unwrap();
    assert!(matches!(
        one.view(),
        ColormapView::Linear {
            space: ColormapSpace::Oklab,
            ..
        }
    ));
    assert_eq!(one.color_at(-1.0), [9; 4]);
    assert_eq!(one.color_at(2.0), [9; 4]);
}

#[test]
fn intervals_are_half_open_and_the_last_match_wins() {
    let cmap = CustomColormap::intervals([
        (0.0, 10.0, [255, 0, 0, 255]),
        (5.0, 15.0, [0, 0, 255, 255]),
        (f64::NEG_INFINITY, -100.0, [1; 4]),
    ])
    .unwrap();
    assert_eq!(cmap.color_at(0.0), [255, 0, 0, 255]);
    assert_eq!(cmap.color_at(7.0), [0, 0, 255, 255]);
    assert_eq!(cmap.color_at(15.0), [0; 4]);
    assert_eq!(cmap.color_at(-1e300), [1; 4]);
    assert_eq!(cmap.color_at(f64::NAN), [0; 4]);
    assert!(matches!(cmap.view(), ColormapView::Intervals(s) if s.len() == 3));
}

#[test]
fn constructors_reject_empty_oversized_and_non_finite_input() {
    let kind = |r: Result<CustomColormap, ColormapError>| r.unwrap_err().kind();
    assert_eq!(kind(CustomColormap::discrete([])), ColormapErrorKind::Empty);
    assert_eq!(
        kind(CustomColormap::linear([], ColormapSpace::Srgb)),
        ColormapErrorKind::Empty
    );
    assert_eq!(
        kind(CustomColormap::intervals([])),
        ColormapErrorKind::Empty
    );

    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            kind(CustomColormap::linear(
                [(0.0, BLACK), (bad, WHITE)],
                ColormapSpace::Srgb
            )),
            ColormapErrorKind::InvalidEntry
        );
    }
    assert_eq!(
        kind(CustomColormap::intervals([(f64::NAN, 1.0, BLACK)])),
        ColormapErrorKind::InvalidEntry
    );

    // The cap counts input entries (before de-duplication), and stops at the first excess
    // entry rather than collecting an unbounded iterator.
    let n = CustomColormap::MAX_ENTRIES;
    assert!(CustomColormap::linear(vec![(1.0, BLACK); n], ColormapSpace::Srgb).is_ok());
    assert_eq!(
        kind(CustomColormap::linear(
            vec![(1.0, BLACK); n + 1],
            ColormapSpace::Srgb
        )),
        ColormapErrorKind::TooManyEntries
    );
    assert_eq!(
        kind(CustomColormap::discrete((0..).map(|k| (k, BLACK)))),
        ColormapErrorKind::TooManyEntries
    );
    assert_eq!(
        kind(CustomColormap::intervals((0..).map(|k| (
            f64::from(k),
            f64::from(k) + 1.0,
            BLACK
        )))),
        ColormapErrorKind::TooManyEntries
    );
}

#[test]
fn rescale_maps_onto_bytes_in_f64() {
    let r = Rescale::new(0.0, 1000.0);
    assert_eq!((r.min(), r.max()), (0.0, 1000.0));
    assert_eq!(r.to_byte(0.0), 0.0);
    assert_eq!(r.to_byte(1000.0), 255.0, "endpoint is exact");
    assert_eq!(r.to_byte(200.0), 51.0);
    assert_eq!(r.to_byte(-1.0), 0.0);
    assert_eq!(r.to_byte(1e300), 255.0);
    assert!(r.to_byte(f64::NAN).is_nan());
    assert_eq!(r.to_index(f64::NAN), 0);
    assert_eq!(r.to_index(999.0), 255);

    assert_eq!(Rescale::new(5.0, 5.0).to_byte(7.0), 0.0, "empty range");
    assert_eq!(Rescale::new(10.0, 0.0).to_byte(0.0), 255.0, "reversed");
    // Exact endpoints even for denominators whose reciprocal is non-exact in binary.
    for hi in [3.0, 7.0, 49.0, 99.0, 1000.0] {
        let rr = Rescale::new(0.0, hi);
        assert_eq!(rr.to_byte(0.0), 0.0);
        assert_eq!(rr.to_byte(hi), 255.0, "hi={hi}");
        assert_eq!(rr.to_index(hi), 255, "hi={hi}");
    }
    // Non-finite bounds consistently map every value to 0.0 / 0.
    for (lo, hi) in [
        (f64::NAN, f64::NAN),
        (f64::NAN, 10.0),
        (0.0, f64::NAN),
        (f64::NEG_INFINITY, f64::INFINITY),
        (0.0, f64::INFINITY),
        (f64::NEG_INFINITY, 0.0),
    ] {
        let degen = Rescale::new(lo, hi);
        assert_eq!(degen.to_byte(1.0), 0.0, "({lo}, {hi})");
        assert_eq!(degen.to_index(1.0), 0, "({lo}, {hi})");
    }
    let wide = Rescale::new(-f64::MAX, f64::MAX);
    assert_eq!(wide, Rescale::new(-f64::MAX, f64::MAX));
    assert_eq!(wide.to_byte(0.0), 127.5, "no overflow");

    // Feeding a ramp and an interval map.
    let ramp = gray_ramp(0.0, 255.0);
    assert_eq!(ramp.color_at(r.to_byte(500.0)), [128, 128, 128, 255]);
    let spans = CustomColormap::intervals([(0.0, 128.0, BLACK), (128.0, 256.0, WHITE)]).unwrap();
    assert_eq!(spans.color_at(r.to_byte(200.0)), BLACK);
    assert_eq!(spans.color_at(r.to_byte(800.0)), WHITE);
    // A discrete map takes the rounded byte.
    let classes = CustomColormap::discrete([(128, WHITE)]).unwrap();
    assert_eq!(classes.color_at(f64::from(r.to_index(500.0))), WHITE);
}

#[test]
fn colormap_space_parses_and_displays() {
    for space in [ColormapSpace::Srgb, ColormapSpace::Oklab] {
        assert_eq!(space.to_string().parse(), Ok(space));
        assert_eq!(space.as_str().parse::<ColormapSpace>(), Ok(space));
        assert_eq!(space.as_ref(), space.as_str());
    }
    assert_eq!(" OKLab ".parse(), Ok(ColormapSpace::Oklab));
    let err = "lab".parse::<ColormapSpace>().unwrap_err();
    assert_eq!(err.kind(), ColormapErrorKind::UnknownName);
    assert!(
        err.message().contains("colormap space"),
        "expected human-readable error, got: {}",
        err.message()
    );
}

#[test]
fn to_byte_preserves_tiny_offsets_in_both_directions() {
    let u = f64::from_bits(1);
    for end in [2.0, -2.0] {
        let scale = Rescale::new(0.0, end);
        let step = u.copysign(end);
        assert_eq!(scale.to_byte(step), 128.0 * u);
        assert_eq!(scale.to_byte(3.0 * step), 382.0 * u);
        assert_eq!(scale.to_byte(-step), 0.0);
    }
}

#[test]
fn subnormal_spans_map_endpoints_and_midpoint() {
    let u = f64::from_bits(1);
    let r = Rescale::new(0.0, u);
    assert_eq!(r.to_byte(u), 255.0);
    assert_eq!(r.to_index(u), 255);
    let ramp = gray_ramp(0.0, 2.0 * u);
    assert_eq!(ramp.color_at(u), [128, 128, 128, 255]);
}

#[test]
fn signed_zero_keys_keep_last_stop() {
    let red = [255, 0, 0, 255];
    let blue = [0, 0, 255, 255];
    let cmap = CustomColormap::linear(
        [(0.0, red), (-0.0, blue), (1.0, WHITE)],
        ColormapSpace::Srgb,
    )
    .unwrap();
    assert_eq!(cmap.color_at(0.0), blue);
    assert_eq!(cmap.color_at(-0.0), blue);
}

#[test]
fn color_at_rescaled_and_batch_apply_match_scalar_lookups() {
    let values = [
        -10.0f32,
        0.0,
        5.0,
        5.5,
        127.0,
        255.0,
        300.0,
        500.0,
        1000.0,
        1500.0,
        f32::NAN,
        f32::INFINITY,
    ];
    let maps = [
        CustomColormap::discrete([(0, BLACK), (127, [1, 2, 3, 255]), (255, WHITE)]).unwrap(),
        CustomColormap::discrete([(-10, [9, 8, 7, 255]), (127, [1, 2, 3, 255]), (300, WHITE)])
            .unwrap(),
        CustomColormap::linear([(0.0, BLACK), (255.0, WHITE)], ColormapSpace::Srgb).unwrap(),
        CustomColormap::linear(
            [(0.0, [0, 0, 255, 255]), (255.0, [255, 255, 0, 255])],
            ColormapSpace::Oklab,
        )
        .unwrap(),
        CustomColormap::intervals([(0.0, 128.0, BLACK), (128.0, 256.0, WHITE)]).unwrap(),
        CustomColormap::intervals([(0.0, 127.5, BLACK), (127.5, 256.0, WHITE)]).unwrap(),
    ];

    for (cmap, rounding) in maps.iter().flat_map(|m| {
        [Rounding::Nearest, Rounding::Truncate, Rounding::TruncateF32].map(|r| (m, r))
    }) {
        let rescale = Rescale::new(0.0, 1000.0).with_rounding(rounding);
        assert_eq!(cmap.view(), cmap.view());
        let mut out = vec![[0u8; 4]; values.len()];
        cmap.apply_f32(&values, &mut out);
        for (&v, &got) in values.iter().zip(&out) {
            assert_eq!(got, cmap.color_at(f64::from(v)), "apply_f32({v})");
        }

        let collapsed = Rescale::new(1.0, 1.0);
        let mut missing = [[255; 4]];
        cmap.apply_f32_rescaled(&[f32::NAN], collapsed, &mut missing);
        assert_eq!(missing, [[0; 4]]);
        assert_eq!(cmap.color_at_rescaled(f64::NAN, collapsed), [0; 4]);

        let mut out_rescaled = vec![[0u8; 4]; values.len()];
        cmap.apply_f32_rescaled(&values, rescale, &mut out_rescaled);
        for (&v, &got) in values.iter().zip(&out_rescaled) {
            let expected = cmap.color_at_rescaled(f64::from(v), rescale);
            assert_eq!(got, expected, "apply_f32_rescaled({v}, {rounding:?})");
            let via_scalar = match cmap.view() {
                _ if v.is_nan() => [0; 4],
                ColormapView::Linear { .. } | ColormapView::Intervals(_)
                    if rounding == Rounding::Nearest =>
                {
                    cmap.color_at(rescale.to_byte(f64::from(v)))
                }
                _ => cmap.color_at(f64::from(rescale.to_index(f64::from(v)))),
            };
            assert_eq!(expected, via_scalar, "color_at_rescaled({v}, {rounding:?})");
        }
    }
}

#[test]
fn rescale_preserves_exact_division_for_discrete_palette_selection() {
    let r = Rescale::new(0.0, 105.0);
    assert_eq!(r.to_byte(21.0), 51.0);
    assert_eq!(r.to_index(21.0), 51);

    let rev = Rescale::new(105.0, 0.0);
    assert_eq!(rev.to_byte(84.0), 51.0);
    assert_eq!(rev.to_index(84.0), 51);

    let c50 = [50, 0, 0, 255];
    let c51 = [51, 255, 0, 255];
    let cmap = CustomColormap::discrete([(50, c50), (51, c51)]).unwrap();
    assert_eq!(cmap.color_at_rescaled(21.0, r), c51);
    assert_eq!(cmap.color_at_rescaled(84.0, rev), c51);

    let mut batch = [[0u8; 4]; 1];
    cmap.apply_f32_rescaled(&[21.0], r, &mut batch);
    assert_eq!(batch[0], c51);
    cmap.apply_f32_rescaled(&[84.0], rev, &mut batch);
    assert_eq!(batch[0], c51);
}

#[test]
fn linear_stops_return_exact_rgba_at_interior_stops_in_srgb_and_oklab() {
    // High-contrast outer stops surrounding arbitrary interior colors test exact stop recovery
    // without srgb -> oklab -> srgb round-trip or f32 lerp drift.
    let interior_colors = [
        [0, 0, 0, 0],
        [1, 2, 3, 4],
        [127, 64, 193, 200],
        [254, 1, 128, 255],
        [255, 255, 255, 128],
    ];
    for space in [ColormapSpace::Srgb, ColormapSpace::Oklab] {
        for &mid in &interior_colors {
            let cmap = CustomColormap::linear(
                [
                    (0.0, [255, 0, 255, 255]),
                    (0.5, mid),
                    (1.0, [0, 255, 0, 255]),
                ],
                space,
            )
            .unwrap();
            assert_eq!(cmap.color_at(0.0), [255, 0, 255, 255], "space={space:?}");
            assert_eq!(
                cmap.color_at(0.5),
                mid,
                "interior stop drifted for {mid:?} in {space:?}"
            );
            assert_eq!(cmap.color_at(1.0), [0, 255, 0, 255], "space={space:?}");

            let mut out = [[0u8; 4]; 3];
            cmap.apply_f32(&[0.0, 0.5, 1.0], &mut out);
            assert_eq!(out, [[255, 0, 255, 255], mid, [0, 255, 0, 255]]);
        }
    }
}

#[test]
fn rescale_rounds_half_up() {
    let r = Rescale::new(0.0, 255.0);
    assert_eq!(r.to_index(0.49), 0);
    assert_eq!(r.to_index(0.5), 1);
    assert_eq!(r.to_index(254.5), 255);
    assert_eq!(Rescale::new(0.3, 1.0).to_index(f64::from(0.3_f32)), 0);
}

#[test]
fn rescale_to_index_matches_rounded_byte() {
    let unit = Rescale::new(0.0, 1.0);
    for k in 0..=255u8 {
        let v = f64::from(k) / 255.0;
        assert_eq!(unit.to_index(v), k, "k={k} (v={v})");
        assert_eq!(unit.to_index(v), unit.to_byte(v).round() as u8, "k={k}");
    }
    assert_eq!(unit.to_byte(0.6), 153.0);
    assert_eq!(unit.to_index(0.6), 153);
    assert_eq!(unit.to_index(1.0_f64.next_down()), 255);
    assert_eq!(unit.to_index(1.0), 255);

    // Consistency with to_byte rounding across forward, reversed, extreme, and subnormal ranges.
    let tiny10 = f64::from_bits(10);
    let tiny1000 = f64::from_bits(1000);
    let cases = [
        (
            Rescale::new(-1.0, 2.0),
            vec![1.0_f64.next_down(), 1.0, 1.0_f64.next_up()],
        ),
        (
            Rescale::new(2.0, -1.0),
            vec![0.0_f64.next_up(), 0.0, (-1.0_f64).next_up(), -1.0, 2.0],
        ),
        (
            Rescale::new(-f64::MAX, f64::MAX),
            vec![-f64::MAX, 0.0, f64::MAX.next_down(), f64::MAX],
        ),
        (Rescale::new(0.0, tiny10), vec![tiny10.next_down(), tiny10]),
        (
            Rescale::new(0.0, tiny1000),
            vec![tiny1000.next_down(), tiny1000],
        ),
    ];
    for (r, probes) in cases {
        for v in probes {
            assert_eq!(
                r.to_index(v),
                r.to_byte(v).round() as u8,
                "range=({}, {}) v={v:e}",
                r.min(),
                r.max()
            );
        }
        assert_eq!(r.to_index(f64::NAN), 0);
    }
}

/// The specification: the last span with `lo <= key < hi`, else transparent.
fn reference_interval(spans: &[(f64, f64, [u8; 4])], key: f64) -> [u8; 4] {
    spans
        .iter()
        .rev()
        .find(|&&(lo, hi, _)| key >= lo && key < hi)
        .map_or([0; 4], |&(_, _, c)| c)
}

fn next_up(x: f64) -> f64 {
    if x == f64::INFINITY || x.is_nan() {
        return x;
    }
    if x == 0.0 {
        return f64::from_bits(1);
    }
    let b = x.to_bits();
    f64::from_bits(if x > 0.0 { b + 1 } else { b - 1 })
}

fn next_down(x: f64) -> f64 {
    -next_up(-x)
}

/// Keys around every bound (the bound and its neighbours by one ULP) plus special values.
fn probe_keys(spans: &[(f64, f64, [u8; 4])]) -> Vec<f64> {
    let mut keys = vec![
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::MAX,
        f64::MIN,
        0.0,
        -0.0,
        f64::MIN_POSITIVE,
    ];
    for &(lo, hi, _) in spans {
        for b in [lo, hi] {
            keys.extend([b, next_up(b), next_down(b)]);
        }
    }
    keys
}

fn assert_interval_parity(spans: &[(f64, f64, [u8; 4])]) {
    let cmap = CustomColormap::intervals(spans.iter().copied()).unwrap();
    assert!(matches!(cmap.view(), ColormapView::Intervals(s) if s == spans));
    let keys = probe_keys(spans);
    for &key in &keys {
        let want = reference_interval(spans, key);
        assert_eq!(cmap.color_at(key), want, "key {key:e}");
        if key.fract() == 0.0 && key.abs() < 9.0e15 {
            assert_eq!(cmap.color_at_i64(key as i64), want, "i64 key {key:e}");
        }
    }
    // f32 inputs go through the same table.
    let f32s: Vec<f32> = keys.iter().map(|&k| k as f32).collect();
    let mut out = vec![[0u8; 4]; f32s.len()];
    cmap.apply_f32(&f32s, &mut out);
    for (&v, &got) in f32s.iter().zip(&out) {
        assert_eq!(got, reference_interval(spans, f64::from(v)), "f32 {v:e}");
    }
}

#[test]
fn flattened_intervals_match_a_linear_scan() {
    let c = |n: u8| [n, n, n, 255];
    let inf = f64::INFINITY;
    // Overlapping, nested, touching, duplicated and out-of-order spans.
    assert_interval_parity(&[
        (0.0, 10.0, c(1)),
        (5.0, 15.0, c(2)),
        (2.0, 3.0, c(3)),
        (20.0, 30.0, c(4)),
        (10.0, 20.0, c(5)),
        (0.0, 10.0, c(6)),
    ]);
    // Earlier span re-exposed after a later nested one closes.
    assert_interval_parity(&[(0.0, 100.0, c(1)), (40.0, 60.0, c(2))]);
    // Open-ended spans and infinities.
    assert_interval_parity(&[(-inf, 0.0, c(1)), (0.0, inf, c(2))]);
    assert_interval_parity(&[(-inf, inf, c(1)), (0.0, 1.0, c(2))]);
    // Signed zeros and subnormal / extreme bounds.
    assert_interval_parity(&[(-0.0, 1.0, c(1)), (-1.0, 0.0, c(2))]);
    assert_interval_parity(&[(f64::MIN, f64::MAX, c(1)), (f64::from_bits(1), 1.0, c(2))]);
    // Bounds one ULP apart.
    let x = 1.0;
    assert_interval_parity(&[(x, next_up(x), c(1)), (next_down(x), x, c(2))]);
    // Integer keys beyond 2^53 are compared exactly.
    let cmap = CustomColormap::intervals([(0.0, 9_223_372_036_854_775_808.0, c(1))]).unwrap();
    assert_eq!(cmap.color_at_i64(i64::MAX), c(1));
    assert_eq!(cmap.color_at_i64(-1), [0; 4]);
}

#[test]
fn sorted_disjoint_intervals_match_a_linear_scan() {
    let spans = [
        (f64::NEG_INFINITY, -0.0, BLACK),
        (0.0, 1.0, WHITE),
        (1.0, 2.0, BLACK),
        (next_up(2.0), f64::INFINITY, WHITE),
    ];
    assert_interval_parity(&spans);
    let cmap = CustomColormap::intervals(spans).unwrap();
    assert_eq!(cmap.color_at(-0.0), WHITE);
    assert_eq!(cmap.color_at(0.0), WHITE);
    assert_eq!(cmap.color_at(1.0), BLACK);
    assert_eq!(cmap.color_at(2.0), [0; 4]);
    assert_eq!(cmap.color_at(f64::INFINITY), [0; 4]);

    // Alternate shared endpoints and gaps, with a distinct colour per span.
    let large: Vec<_> = (0..1024_u32)
        .map(|i| {
            let lo = f64::from(i) * 2.0;
            (lo, lo + 2.0 - f64::from(i % 2), (i + 1).to_le_bytes())
        })
        .collect();
    assert_interval_parity(&large);
}

#[test]
fn late_overlap_or_out_of_order_span_preserves_last_match() {
    let prefix = [(-2.0, 0.0, BLACK), (0.0, 3.0, WHITE), (4.0, 6.0, BLACK)];
    for last in [(5.0, 7.0, WHITE), (1.0, 2.0, BLACK), (3.0, 4.0, WHITE)] {
        let mut spans = prefix.to_vec();
        spans.push(last);
        assert_interval_parity(&spans);
    }
}

#[test]
fn flattened_intervals_match_a_linear_scan_for_4096_spans() {
    // Deterministic pseudo-random spans on a coarse grid so bounds collide and overlap.
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let spans: Vec<_> = (0..CustomColormap::MAX_ENTRIES)
        .map(|i| {
            let lo = (next() % 1500) as f64 * 0.5;
            let hi = lo + (1 + next() % 1500) as f64 * 0.5;
            (lo, hi, [i as u8, (i >> 8) as u8, 7, 255])
        })
        .collect();
    assert_interval_parity(&spans);
    // Plus a sweep of regular keys, including every half-step.
    let cmap = CustomColormap::intervals(spans.iter().copied()).unwrap();
    for k in -4..1510 {
        let key = f64::from(k) * 0.5;
        assert_eq!(cmap.color_at(key), reference_interval(&spans, key), "{key}");
    }
}

#[test]
fn interval_bounds_must_be_strictly_increasing() {
    let inf = f64::INFINITY;
    for (lo, hi) in [
        (5., 5.),
        (8., 2.),
        (-0., 0.),
        (inf, inf),
        (-inf, -inf),
        (inf, -inf),
        (0., f64::NAN),
    ] {
        let err = CustomColormap::intervals([(0., 10., WHITE), (lo, hi, BLACK)]).unwrap_err();
        assert_eq!(err.kind(), ColormapErrorKind::InvalidEntry);
    }
    assert_interval_parity(&[(-inf, -1., BLACK), (-1., 1., WHITE), (1., inf, BLACK)]);
}

#[test]
fn truncating_rescale_reads_interval_colors_from_the_byte_table() {
    fn next(state: &mut u64) -> u64 {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        *state
    }
    // A positive width: whole, half or fine fraction of a byte.
    fn width(state: &mut u64) -> f64 {
        let r = next(state);
        let whole = ((r >> 2) % 40) as f64;
        match r % 3 {
            0 => whole + 1.0,
            1 => whole + 0.5,
            _ => whole + (1 + (r >> 8) % 999) as f64 / 1000.0,
        }
    }
    // A start between -20 and 260, on the same kinds of grid.
    fn start(state: &mut u64) -> f64 {
        width(state) * 7.0 - 20.0
    }
    let inf = f64::INFINITY;
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    for map in 0..300 {
        // Sorted spans (touching or with gaps) take the one-pass build; the rest overlap.
        let sorted = next(&mut state).is_multiple_of(2);
        let mut cursor = start(&mut state);
        let mut spans = Vec::new();
        for i in 0..1 + next(&mut state) % 8 {
            let lo = if !sorted {
                start(&mut state)
            } else if next(&mut state).is_multiple_of(2) {
                cursor
            } else {
                cursor + width(&mut state)
            };
            cursor = lo + width(&mut state);
            spans.push((lo, cursor, [i as u8 + 1, map as u8, 0, 255]));
        }
        if next(&mut state).is_multiple_of(8) {
            spans[0].0 = -inf;
        }
        if next(&mut state).is_multiple_of(8) {
            spans.last_mut().unwrap().1 = inf;
        }
        let cmap = CustomColormap::intervals(spans.iter().copied()).unwrap();
        let Repr::Intervals(intervals) = &cmap.repr else {
            unreachable!()
        };

        let a = start(&mut state);
        let b = a + 10.0 * width(&mut state);
        let ranges = [
            (0.0, 255.0),
            (a, b),
            (b, a),
            (a, a),
            (f64::NAN, b),
            (a, inf),
            (-inf, inf),
        ];
        for (min, max) in ranges {
            // Every byte's midpoint and lower edge, the ends, and values past them.
            let mut values = vec![f64::NAN, inf, -inf, f64::MAX, -f64::MAX, min, max];
            for k in 0..=255 {
                for t in [f64::from(k), f64::from(k) + 0.5] {
                    values.push(min + (max - min) * t / 255.0);
                }
            }
            let f32s: Vec<f32> = values.iter().map(|&v| v as f32).collect();
            for rounding in [Rounding::Truncate, Rounding::TruncateF32] {
                let rescale = Rescale::new(min, max).with_rounding(rounding);
                let want = |v: f64| {
                    if v.is_nan() {
                        [0; 4]
                    } else {
                        intervals.lookup(f64::from(rescale.to_index(v)))
                    }
                };
                let at = format!("{spans:?} on {min}..{max} with {rounding:?}");
                for &v in &values {
                    assert_eq!(cmap.color_at_rescaled(v, rescale), want(v), "{v} in {at}");
                }
                let mut out = vec![[0; 4]; f32s.len()];
                cmap.apply_f32_rescaled(&f32s, rescale, &mut out);
                for (&v, &got) in f32s.iter().zip(&out) {
                    assert_eq!(got, want(f64::from(v)), "f32 {v} in {at}");
                }
            }
        }
    }
}

#[test]
fn float32_rescale_rounds_near_endpoints() {
    let lut = ColormapLut::from_fn(|i| [i, i, i, 255]);
    let map =
        CustomColormap::discrete((0..=255u8).map(|i| (i64::from(i), lut.rgba_at(i)))).unwrap();
    let check = |lo, hi, pixels: &[f32], indices: &[u8]| {
        let scale = Rescale::new(lo, hi);
        let expected: Vec<_> = indices.iter().map(|&i| lut.rgba_at(i)).collect();
        let mut out = vec![[0; 4]; pixels.len()];
        lut.apply_f32(pixels, scale, out.as_flattened_mut());
        assert_eq!(out, expected, "LUT {lo}..{hi}");
        out.fill([0; 4]);
        map.apply_f32_rescaled(pixels, scale, &mut out);
        assert_eq!(out, expected, "discrete {lo}..{hi}");
    };
    for end in [0.7, 0.1, 0.3, 0.6, 0.9] {
        let x = end as f32;
        check(0.0, end, &[x, x.next_down(), 0.0], &[255, 255, 0]);
        check(end, 0.0, &[x, 0.0], &[0, 255]);
    }
    check(0.1, 0.7, &[0.1, 0.7], &[0, 255]);
    check(0.0, 1e-45, &[0.0, f32::from_bits(1)], &[0, 255]);
    check(1.0, 1.0 + 1e-10, &[1.0, 1.0f32.next_up()], &[0, 255]);
    check(1e7 + 0.5, 1e7, &[1e7], &[255]);
    check(0.0, 1e40, &[f32::MAX], &[9]);
    check(-1e40, 1e40, &[0.0], &[128]);
    check(0.0, f64::INFINITY, &[1.0], &[0]);
    let scale = Rescale::new(0.0, 0.7);
    assert_eq!(scale.to_index(f64::from(0.7f32)), 255);
    let pixels = [f32::NAN, f32::NEG_INFINITY, f32::INFINITY];
    let mut out = [[0; 4]; 3];
    lut.apply_f32(&pixels, scale, out.as_flattened_mut());
    assert_eq!(out, [[0; 4]; 3]);
    map.apply_f32_rescaled(&pixels, scale, &mut out);
    assert_eq!(out, [[0; 4], BLACK, WHITE]);
}

#[test]
fn float32_rescaled_custom_maps_keep_fractional_coordinates() {
    let scale = Rescale::new(0.0, 0.7);
    let v = 0.7_f32;
    let x = scale.to_byte(f64::from(v));
    assert!((254.5..255.0).contains(&x));
    let check = |map: CustomColormap, expected| {
        let mut out = [[0; 4]];
        map.apply_f32_rescaled(&[v], scale, &mut out);
        assert_eq!(out[0], expected);
        assert_eq!(out[0], map.color_at_rescaled(f64::from(v), scale));
    };
    check(gray_ramp(0.0, 255.0), WHITE);
    check(
        CustomColormap::linear([(0.0, BLACK), (255.0, WHITE)], ColormapSpace::Oklab).unwrap(),
        WHITE,
    );
    check(
        CustomColormap::intervals([(254.0, 255.0, BLACK), (255.0, 256.0, WHITE)]).unwrap(),
        BLACK,
    );
    check(
        CustomColormap::intervals([(255.0, 256.0, WHITE)]).unwrap(),
        [0; 4],
    );
}
