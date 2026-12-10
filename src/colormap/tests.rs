use super::*;
use crate::error::ParseColormapErrorKind;

#[test]
fn sparse_classes_are_exact_and_last_matching_interval_wins() {
    let palette = CustomColormap::from_json_str(r##"{"255":"#f00"}"##, true).unwrap();
    assert_eq!(palette.lookup(7.0, 0.0, 255.0 / 7.0), [255, 0, 0, 255]);
    let map = CustomColormap::from_json_str(r##"{"1":"#f00"}"##, false).unwrap();
    assert_eq!(map.lookup(0.75, 0.0, 1.0), [0; 4]);
    let intervals =
        CustomColormap::from_json_str(r##"[[[0,10],"#f00"],[[5,15],"#00f"]]"##, false).unwrap();
    assert_eq!(intervals.lookup(7.0, 0.0, 1.0), [0, 0, 255, 255]);
}

#[test]
fn a_band_with_no_colour_map_is_drawn_as_its_own_byte() {
    let lut = ColormapName::Grayscale.lut();
    for level in 0..=255u8 {
        assert_eq!(lut.rgb[usize::from(level)], [level; 3], "grey {level}");
        assert_eq!(
            lut.rgba_u32[usize::from(level)],
            u32::from_le_bytes([level, level, level, 255]),
            "grey {level}"
        );
    }
    // The colour map TiTiler calls `gray` is another table, matplotlib's, and stays so.
    let named = ColormapName::from_str_opt("gray").expect("a colour map called gray");
    assert_ne!(named, ColormapName::Grayscale);
    assert_eq!(named.lut().rgb[33], [32; 3]);
}

#[test]
fn named_constants_and_aliases_resolve_to_single_catalog_table() {
    for (name, constant) in [
        ("viridis", ColormapName::Viridis),
        ("magma", ColormapName::Magma),
        ("plasma", ColormapName::Plasma),
        ("inferno", ColormapName::Inferno),
        ("turbo", ColormapName::Turbo),
        ("terrain", ColormapName::Terrain),
        ("coolwarm", ColormapName::Coolwarm),
        ("rdylgn", ColormapName::Ndvi),
        ("ndvi", ColormapName::Ndvi),
    ] {
        let parsed = ColormapName::from_str_opt(name).expect(name);
        assert_eq!(
            parsed, constant,
            "{name} should resolve to identical Catalog variant"
        );
        assert_eq!(parsed.lut().rgb, constant.lut().rgb, "{name} LUT bytes");
    }
    // grey is an alias for matplotlib's `gray`; grayscale is the identity ramp.
    let gray = ColormapName::from_str_opt("gray").unwrap();
    assert_eq!(ColormapName::from_str_opt("grey").unwrap(), gray);
    assert_eq!(
        ColormapName::from_str_opt("grayscale"),
        Some(ColormapName::Grayscale)
    );
    assert_eq!(
        ColormapName::from_str_opt("GRAYSCALE"),
        Some(ColormapName::Grayscale)
    );
}

#[test]
fn display_from_str_round_trips_for_every_name() {
    let g = ColormapName::Grayscale;
    assert_eq!(g.to_string(), "grayscale");
    assert_eq!(g.to_string().parse::<ColormapName>().unwrap(), g);
    assert_eq!(" Grayscale ".parse::<ColormapName>().unwrap(), g);
    for idx in 0..crate::COLORMAP_CATALOG_NAMES.len() as u16 {
        let name = ColormapName::Catalog(idx);
        assert_eq!(name.to_string().parse::<ColormapName>().unwrap(), name);
    }
}

#[test]
fn custom_colormap_discrete_direct_and_extra_keys_work_without_rescaling() {
    let json = r##"{"-1":[1,2,3,255],"10":[0,100,0,255],"80":[0,100,200,255],"300":"#ff880080"}"##;
    // Without explicit `?rescale=`, Uint16 rescale (0, 65535) must NOT crush classes into idx 0.
    let cmap = CustomColormap::from_json_str(json, false).unwrap();
    assert!(cmap.uses_direct_lookup());
    let inv_u16 = 255.0 / 65535.0;
    assert_eq!(cmap.lookup(-1.0, 0.0, inv_u16), [1, 2, 3, 255]);
    assert_eq!(cmap.lookup(10.0, 0.0, inv_u16), [0, 100, 0, 255]);
    assert_eq!(cmap.lookup(80.0, 0.0, inv_u16), [0, 100, 200, 255]);
    assert_eq!(cmap.lookup(300.0, 0.0, inv_u16), [255, 136, 0, 128]);
    assert_eq!(cmap.lookup(99.0, 0.0, inv_u16), [0, 0, 0, 0]);

    // With explicit `?rescale=0,1000`, lookup rescales into 0..=255.
    let rescaled =
        CustomColormap::from_json_str(r#"{"0":[10,20,30,255],"255":[200,210,220,255]}"#, true)
            .unwrap();
    assert!(!rescaled.uses_direct_lookup());
    assert_eq!(rescaled.lookup(0.0, 0.0, 255.0 / 1000.0), [10, 20, 30, 255]);
    assert_eq!(
        rescaled.lookup(1000.0, 0.0, 255.0 / 1000.0),
        [200, 210, 220, 255]
    );
}

#[test]
fn custom_colormap_intervals_match_half_open_bounds() {
    let json = r##"[[[0,100],[0,0,255,255]],[[100,500],"#00ff00"]]"##;
    let cmap = CustomColormap::from_json_str(json, false).unwrap();
    assert!(cmap.uses_direct_lookup());
    assert_eq!(cmap.lookup(-0.1, 0.0, 1.0), [0, 0, 0, 0]);
    assert_eq!(cmap.lookup(0.0, 0.0, 1.0), [0, 0, 255, 255]);
    assert_eq!(cmap.lookup(99.9, 0.0, 1.0), [0, 0, 255, 255]);
    assert_eq!(cmap.lookup(100.0, 0.0, 1.0), [0, 255, 0, 255]);
    assert_eq!(cmap.lookup(499.9, 0.0, 1.0), [0, 255, 0, 255]);
    assert_eq!(cmap.lookup(500.0, 0.0, 1.0), [0, 0, 0, 0]);

    // With explicit `?rescale=0,1000`, interval bounds apply to the rescaled 0..=255 value.
    let json_rescaled = r#"[[[0,128],[0,0,255,255]],[[128,256],[255,0,0,255]]]"#;
    let rcmap = CustomColormap::from_json_str(json_rescaled, true).unwrap();
    assert!(!rcmap.uses_direct_lookup());
    let inv = 255.0 / 1000.0;
    assert_eq!(rcmap.lookup(200.0, 0.0, inv), [0, 0, 255, 255]); // 51 -> [0, 128)
    assert_eq!(rcmap.lookup(800.0, 0.0, inv), [255, 0, 0, 255]); // 204 -> [128, 256)
}

#[test]
fn custom_colormap_linear_interpolates_stops() {
    let json = r##"{"0":"#0000ff","255":"#ff0000"}"##;
    let cmap = CustomColormap::from_json_str_with_type(json, false, true).unwrap();
    assert_eq!(cmap.lookup(0.0, 0.0, 1.0), [0, 0, 255, 255]);
    assert_eq!(cmap.lookup(255.0, 0.0, 1.0), [255, 0, 0, 255]);
    let mid = cmap.lookup(127.5, 0.0, 1.0);
    assert!((mid[0] as i32 - 128).abs() <= 1);
    assert_eq!(mid[1], 0);
    assert!((mid[2] as i32 - 128).abs() <= 1);
    assert_eq!(mid[3], 255);
}

#[test]
fn custom_colormap_empty_is_none_in_parse_opt_and_malformed_is_rejected() {
    // Empty discrete, linear, and interval colormaps return Ok(None) via parse_opt (TiTiler parity).
    assert!(
        CustomColormap::parse_opt("{}", false, false)
            .unwrap()
            .is_none()
    );
    assert!(
        CustomColormap::parse_opt("{ }", false, true)
            .unwrap()
            .is_none()
    );
    assert!(
        CustomColormap::parse_opt("[]", false, false)
            .unwrap()
            .is_none()
    );

    // Non-optional from_json_str* still rejects empty inputs.
    let err = CustomColormap::from_json_str("{}", false).unwrap_err();
    assert!(
        err.message().contains("at least one"),
        "unexpected error: {err}"
    );
    let err = CustomColormap::from_json_str_with_type("{}", false, true).unwrap_err();
    assert!(
        err.message().contains("at least one"),
        "unexpected error: {err}"
    );
    let err = CustomColormap::from_json_str("[]", false).unwrap_err();
    assert!(
        err.message().contains("at least one"),
        "unexpected error: {err}"
    );

    // Invalid keys, colors, channels, hex signs, and top-level types must error in both modes.
    for bad in [
        r#"{"a":"zz"}"#,
        r##"{"0":"#0000ff","a":"#ff0000"}"##,
        r#"{"0":"zz"}"#,
        r#"{"0":null}"#,
        r##"{"0":"#ff0000zz"}"##,
        r##"{"0":"#+f+f+f"}"##,
        r##"{"0":"#+f+f+f+f"}"##,
        r##"{"0":"#12345"}"##,
        r#"{"0":["a","b","c"]}"#,
        r#"{"0":[1,2]}"#,
        r#"{"0":[1,2,3,4,5]}"#,
        r#"{"0":[-1,0,0]}"#,
        r#"{"0":[-1.0,0,0]}"#,
        r#"{"0":[256,0,0]}"#,
        r#"{"0":[256.0,0,0]}"#,
        r#"{"0":[127.5,0,0]}"#,
        "42",
        "null",
        r#""viridis""#,
    ] {
        assert!(
            CustomColormap::parse_opt(bad, false, false).is_err(),
            "discrete should reject {bad}"
        );
        assert!(
            CustomColormap::parse_opt(bad, false, true).is_err(),
            "linear should reject {bad}"
        );
    }

    // Linear mode also rejects non-finite stop keys.
    for bad in [r##"{"NaN":"#ff0000"}"##, r##"{"inf":"#ff0000"}"##] {
        assert!(
            CustomColormap::parse_opt(bad, false, true).is_err(),
            "linear should reject {bad}"
        );
    }

    // Valid 3/4-channel RGB(A) arrays (including integral floats) and 3/4/6/8-digit hex parse cleanly.
    let discrete = CustomColormap::parse_opt(
        r##"{"1":[10,20,30],"2":"#112233","3":"#11223344","4":"#f0a","5":"#f0a8","6":"0f8","7":[255.0,0.0,128.0],"8":[10.0,20,30.0,255.0]}"##,
        false,
        false,
    )
    .unwrap()
    .unwrap();
    assert_eq!(discrete.lookup(1.0, 0.0, 1.0), [10, 20, 30, 255]);
    assert_eq!(discrete.lookup(2.0, 0.0, 1.0), [0x11, 0x22, 0x33, 255]);
    assert_eq!(discrete.lookup(3.0, 0.0, 1.0), [0x11, 0x22, 0x33, 0x44]);
    assert_eq!(discrete.lookup(4.0, 0.0, 1.0), [0xff, 0x00, 0xaa, 255]);
    assert_eq!(discrete.lookup(5.0, 0.0, 1.0), [0xff, 0x00, 0xaa, 0x88]);
    assert_eq!(discrete.lookup(6.0, 0.0, 1.0), [0x00, 0xff, 0x88, 255]);
    assert_eq!(discrete.lookup(7.0, 0.0, 1.0), [255, 0, 128, 255]);
    assert_eq!(discrete.lookup(8.0, 0.0, 1.0), [10, 20, 30, 255]);

    // Interval colormaps support 3/4/6/8-digit hex and float64 sentinel bounds that overflow f32 to ±inf.
    let interval = CustomColormap::parse_opt(
        r##"[[[-1e308,0],"#00f"],[[0,10],[10.0,20.0,30.0]],[[10,1.7976931348623157e308],"#f008"]]"##,
        false,
        false,
    )
    .unwrap()
    .unwrap();
    assert_eq!(interval.lookup(f32::MIN, 0.0, 1.0), [0, 0, 255, 255]);
    assert_eq!(interval.lookup(-1e30, 0.0, 1.0), [0, 0, 255, 255]);
    assert_eq!(interval.lookup(5.0, 0.0, 1.0), [10, 20, 30, 255]);
    assert_eq!(interval.lookup(1e30, 0.0, 1.0), [255, 0, 0, 0x88]);
    assert_eq!(interval.lookup(f32::MAX, 0.0, 1.0), [255, 0, 0, 0x88]);
}

fn gray_ramp(lo: f32, hi: f32) -> CustomColormap {
    CustomColormap::linear_from_stops(
        vec![(lo, [0, 0, 0, 255]), (hi, [255, 255, 255, 255])],
        true,
        ColormapSpace::Srgb,
    )
    .unwrap()
}

#[test]
fn linear_ramp_with_extreme_finite_stops_weights_midpoint_at_half() {
    // -3e38 - 3e38 overflows f32 to inf; the weight must still be 0.5, not 0.
    let ramp = gray_ramp(-3e38, 3e38);
    assert_eq!(ramp.lookup(0.0, 0.0, 1.0), [128, 128, 128, 255]);
    let ramp = gray_ramp(-f32::MAX, f32::MAX);
    assert_eq!(ramp.lookup(0.0, 0.0, 1.0), [128, 128, 128, 255]);
    // A quarter of the way along.
    assert_eq!(ramp.lookup(-f32::MAX / 2.0, 0.0, 1.0), [64, 64, 64, 255]);
    // Exact extreme stops and beyond-range values clamp to the end colors.
    assert_eq!(ramp.lookup(-f32::MAX, 0.0, 1.0), [0, 0, 0, 255]);
    assert_eq!(ramp.lookup(f32::MAX, 0.0, 1.0), [255; 4]);
    assert_eq!(ramp.lookup(f32::NEG_INFINITY, 0.0, 1.0), [0, 0, 0, 255]);
    assert_eq!(ramp.lookup(f32::INFINITY, 0.0, 1.0), [255; 4]);

    // Same through the JSON parser, in both spaces.
    let json = r##"{"-3e38":"#000000","3e38":"#ffffff"}"##;
    let srgb = CustomColormap::from_json_str_with_type(json, false, true).unwrap();
    assert_eq!(srgb.lookup(0.0, 0.0, 1.0), [128, 128, 128, 255]);
    let oklab = srgb.with_space(ColormapSpace::Oklab);
    let mid = oklab.lookup(0.0, 0.0, 1.0);
    assert!(mid[0] > 64 && mid[0] < 192, "oklab midpoint {mid:?}");
}

#[test]
fn linear_ramp_returns_exact_colors_at_exact_stops() {
    let ramp = CustomColormap::linear_from_stops(
        vec![
            (10.0, [255, 0, 0, 255]),
            (-5.0, [0, 0, 255, 255]),
            (3.5, [0, 255, 0, 128]),
        ],
        true,
        ColormapSpace::Srgb,
    )
    .unwrap();
    assert_eq!(ramp.lookup(-5.0, 0.0, 1.0), [0, 0, 255, 255]);
    assert_eq!(ramp.lookup(3.5, 0.0, 1.0), [0, 255, 0, 128]);
    assert_eq!(ramp.lookup(10.0, 0.0, 1.0), [255, 0, 0, 255]);
    for space in [ColormapSpace::Srgb, ColormapSpace::Oklab] {
        let ramp = ramp.clone().with_space(space);
        assert_eq!(ramp.lookup(3.5, 0.0, 1.0), [0, 255, 0, 128], "{space}");
    }
}

#[test]
fn hand_built_linear_with_mismatched_oklab_cache_does_not_panic() {
    let stops = vec![
        (0.0, [0, 0, 255, 255]),
        (100.0, [0, 255, 0, 255]),
        (200.0, [255, 0, 0, 255]),
    ];
    let proper =
        CustomColormap::linear_from_stops(stops.clone(), true, ColormapSpace::Oklab).unwrap();
    for cache_len in [0usize, 1, 2, 4] {
        let bad = CustomColormap::Linear {
            stops: stops.clone(),
            direct_lookup: true,
            oklab: Some(vec![[0.5, 0.0, 0.0]; cache_len].into_boxed_slice()),
        };
        for v in [-1.0, 0.0, 50.0, 150.0, 199.0, 200.0, 1e9] {
            assert_eq!(
                bad.lookup(v, 0.0, 1.0),
                proper.lookup(v, 0.0, 1.0),
                "cache_len {cache_len}, v {v}"
            );
        }
    }
    // Unsorted / NaN hand-built stops must not panic either.
    let weird = CustomColormap::Linear {
        stops: vec![(5.0, [1; 4]), (f32::NAN, [2; 4]), (-5.0, [3; 4])],
        direct_lookup: true,
        oklab: None,
    };
    for v in [-10.0, 0.0, 10.0, f32::NAN] {
        let _ = weird.lookup(v, 0.0, 1.0);
    }
}

#[test]
fn with_space_srgb_drops_oklab_cache() {
    let json = r##"{"0":"#0000ff","255":"#ffff00"}"##;
    let srgb = CustomColormap::from_json_str_with_type(json, false, true).unwrap();
    let round_trip = srgb
        .clone()
        .with_space(ColormapSpace::Oklab)
        .with_space(ColormapSpace::Srgb);
    assert!(matches!(
        round_trip,
        CustomColormap::Linear { oklab: None, .. }
    ));
    assert_eq!(
        round_trip.lookup(100.0, 0.0, 1.0),
        srgb.lookup(100.0, 0.0, 1.0)
    );
}

#[test]
fn linear_from_stops_rejects_empty_and_non_finite() {
    assert!(CustomColormap::linear_from_stops(vec![], true, ColormapSpace::Srgb).is_err());
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let err = CustomColormap::linear_from_stops(
            vec![(0.0, [0; 4]), (bad, [0; 4])],
            true,
            ColormapSpace::Srgb,
        )
        .unwrap_err();
        assert_eq!(err.kind(), ParseColormapErrorKind::Invalid);
    }
}

#[test]
fn custom_json_size_and_entry_limits_return_typed_errors() {
    // Oversized text is rejected before parsing, by every string entry point.
    let huge = format!(
        r#"{{"0":[0,0,0,255]{}}}"#,
        " ".repeat(CustomColormap::MAX_JSON_BYTES)
    );
    for err in [
        CustomColormap::parse_opt(&huge, false, false).unwrap_err(),
        CustomColormap::from_json_str(&huge, false).unwrap_err(),
        ColormapLut::from_json_str(&huge).unwrap_err(),
    ] {
        assert_eq!(err.kind(), ParseColormapErrorKind::TooLarge, "{err}");
    }

    let n = CustomColormap::MAX_ENTRIES;
    let object = |count: usize| {
        let body: Vec<String> = (0..count)
            .map(|i| format!(r#""{i}":[1,2,3,255]"#))
            .collect();
        format!("{{{}}}", body.join(","))
    };
    let intervals = |count: usize| {
        let body: Vec<String> = (0..count)
            .map(|i| format!(r#"[[{i},{}],[1,2,3,255]]"#, i + 1))
            .collect();
        format!("[{}]", body.join(","))
    };
    for linear in [false, true] {
        assert!(CustomColormap::parse_opt(&object(n), false, linear).is_ok());
        let err = CustomColormap::parse_opt(&object(n + 1), false, linear).unwrap_err();
        assert_eq!(err.kind(), ParseColormapErrorKind::TooManyEntries, "{err}");
    }
    assert!(CustomColormap::parse_opt(&intervals(n), false, false).is_ok());
    let err = CustomColormap::parse_opt(&intervals(n + 1), false, false).unwrap_err();
    assert_eq!(err.kind(), ParseColormapErrorKind::TooManyEntries);
    let err = ColormapLut::from_json_str(&object(n + 1)).unwrap_err();
    assert_eq!(err.kind(), ParseColormapErrorKind::TooManyEntries);

    // Pre-decoded JSON goes through the same entry cap.
    let val: serde_json::Value = serde_json::from_str(&intervals(n + 1)).unwrap();
    let err = CustomColormap::from_json_value(&val, false, false).unwrap_err();
    assert_eq!(err.kind(), ParseColormapErrorKind::TooManyEntries);

    // Ordinary malformed input is `Invalid`.
    let err = CustomColormap::parse_opt("{", false, false).unwrap_err();
    assert_eq!(err.kind(), ParseColormapErrorKind::Invalid);
}

#[test]
fn stale_full_length_oklab_cache_is_ignored() {
    let proper = CustomColormap::linear_from_stops(
        vec![(0.0, [0, 0, 0, 255]), (255.0, [0, 0, 0, 255])],
        true,
        ColormapSpace::Oklab,
    )
    .unwrap();
    // Cache built for black->white, then the white stop edited to black.
    let CustomColormap::Linear { stops, oklab, .. } = CustomColormap::linear_from_stops(
        vec![(0.0, [0, 0, 0, 255]), (255.0, [255, 255, 255, 255])],
        true,
        ColormapSpace::Oklab,
    )
    .unwrap() else {
        unreachable!()
    };
    let mut stops = stops;
    stops[1].1 = [0, 0, 0, 255];
    let stale = CustomColormap::Linear {
        stops,
        direct_lookup: true,
        oklab,
    };
    for v in [0.0, 64.0, 127.5, 200.0, 255.0] {
        assert_eq!(
            stale.lookup(v, 0.0, 1.0),
            proper.lookup(v, 0.0, 1.0),
            "v {v}"
        );
        assert_eq!(stale.lookup(v, 0.0, 1.0), [0, 0, 0, 255], "v {v}");
    }
}

#[test]
fn linear_from_stops_caps_input_count_before_dedup() {
    // The cap bounds the input size, so identical finite stops over the cap are rejected;
    // fuzz target `custom_map` relies on this contract.
    let n = CustomColormap::MAX_ENTRIES + 1;
    let err = CustomColormap::linear_from_stops(vec![(1.0, [1; 4]); n], true, ColormapSpace::Srgb)
        .unwrap_err();
    assert_eq!(err.kind(), ParseColormapErrorKind::TooManyEntries);
    assert!(
        CustomColormap::linear_from_stops(
            vec![(1.0, [1; 4]); CustomColormap::MAX_ENTRIES],
            true,
            ColormapSpace::Srgb
        )
        .is_ok()
    );
}

#[test]
fn out_of_range_catalog_index_is_handled_consistently() {
    let n = crate::COLORMAP_CATALOG_NAMES.len() as u16;
    let last = ColormapName::Catalog(n - 1);
    assert!(ColormapName::from_index(n).is_none());
    assert_eq!(ColormapName::from_index(n - 1), Some(last));
    for bad in [ColormapName::Catalog(n), ColormapName::Catalog(u16::MAX)] {
        assert!(!bad.is_valid());
        assert!(bad.try_lut().is_none());
        assert!(bad.try_as_str().is_none());
        // Infallible accessors agree with each other (never "unknown").
        assert_eq!(bad.as_str(), last.as_str());
        assert_eq!(bad.to_string(), last.as_str());
        assert!(std::ptr::eq(bad.lut(), last.lut()));
        assert_eq!(bad.to_string().parse::<ColormapName>().unwrap(), last);
    }
    for good in [last, ColormapName::Catalog(0), ColormapName::Grayscale] {
        assert!(good.is_valid());
        assert_eq!(good.try_as_str(), Some(good.as_str()));
        assert!(std::ptr::eq(good.try_lut().unwrap(), good.lut()));
    }
}

#[test]
fn oklab_mode_is_a_flag_with_no_precomputed_table() {
    let stops = vec![(0.0, [0, 0, 255, 255]), (10.0, [255, 255, 0, 255])];
    let ok = CustomColormap::linear_from_stops(stops.clone(), true, ColormapSpace::Oklab).unwrap();
    let CustomColormap::Linear { oklab, .. } = &ok else {
        unreachable!()
    };
    assert_eq!(
        oklab.as_deref().map(<[_]>::len),
        Some(0),
        "no per-stop table"
    );
    // The lookup is exactly the OKLab lerp of the enclosing stops.
    let (p, q) = (
        crate::oklab::srgb_to_oklab([0, 0, 255]),
        crate::oklab::srgb_to_oklab([255, 255, 0]),
    );
    let expect = crate::oklab::oklab_to_srgb(std::array::from_fn(|k| p[k] + 0.5 * (q[k] - p[k])));
    assert_eq!(ok.lookup(5.0, 0.0, 1.0)[..3], expect);
    // ...and differs from sRGB interpolation.
    let srgb = CustomColormap::linear_from_stops(stops, true, ColormapSpace::Srgb).unwrap();
    assert_ne!(ok.lookup(5.0, 0.0, 1.0), srgb.lookup(5.0, 0.0, 1.0));
    // A lone stop stays on the sRGB path.
    let one =
        CustomColormap::linear_from_stops(vec![(1.0, [9; 4])], true, ColormapSpace::Oklab).unwrap();
    assert!(matches!(one, CustomColormap::Linear { oklab: None, .. }));
}

#[test]
fn discrete_extra_never_shadows_or_leaks_into_the_byte_range() {
    // Parsers route 0..=255 into the LUT and only other keys into `extra`.
    let json = r##"{"5":"#010203","-5":"#040506","256":"#070809"}"##;
    let CustomColormap::Discrete { lut, extra, .. } =
        CustomColormap::from_json_str(json, false).unwrap()
    else {
        unreachable!()
    };
    assert!(extra.keys().all(|k| !(0..=255).contains(k)));
    assert_eq!(lut.rgba_u32[5].to_le_bytes(), [1, 2, 3, 255]);
    assert_eq!(extra.len(), 2);
    // Palette entries past 255 go to `extra`, the first 256 to the LUT.
    let entries: Vec<[u8; 4]> = (0..300u16).map(|i| [i as u8, 1, 2, 255]).collect();
    let CustomColormap::Discrete { extra, .. } = CustomColormap::from_rgba_palette(&entries) else {
        unreachable!()
    };
    assert!(extra.keys().all(|k| (256..300).contains(k)) && extra.len() == 44);

    // A hand-built shadowed `extra` entry loses to the LUT.
    let mut shadow = CustomColormap::from_json_str(r##"{"5":"#010203"}"##, false).unwrap();
    if let CustomColormap::Discrete { extra, .. } = &mut shadow {
        extra.insert(5, [9, 9, 9, 9]);
    }
    assert_eq!(shadow.lookup(5.0, 0.0, 1.0), [1, 2, 3, 255]);
}

#[test]
fn direct_lookup_ignores_rescale_and_rescaled_lookup_never_reaches_extra() {
    let json = r##"{"2":"#010203","300":"#070809"}"##;
    let direct = CustomColormap::from_json_str(json, false).unwrap();
    assert!(direct.uses_direct_lookup());
    // Whatever the rescale, raw values are looked up.
    for (min, inv) in [(0.0, 1.0), (0.0, 255.0 / 65535.0), (100.0, 0.5)] {
        assert_eq!(direct.lookup(2.0, min, inv), [1, 2, 3, 255]);
        assert_eq!(direct.lookup(300.0, min, inv), [7, 8, 9, 255]);
    }
    assert_eq!(direct.lookup_range(300.0, 0.0, 65535.0), [7, 8, 9, 255]);
    // With an explicit rescale the value is mapped into 0..=255 first, so `extra` (keys
    // outside that range) is unreachable and the LUT is indexed by the scaled byte.
    let scaled = CustomColormap::from_json_str(json, true).unwrap();
    assert!(!scaled.uses_direct_lookup());
    assert_eq!(scaled.lookup_range(2.0, 0.0, 255.0), [1, 2, 3, 255]);
    assert_eq!(scaled.lookup_range(1e9, 0.0, 255.0), [0; 4]);
    assert_eq!(scaled.lookup_range(300.0, 0.0, 300.0), [0; 4]);
}
