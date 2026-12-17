use super::*;
use crate::ColormapView;

const LINEAR: JsonKind = JsonKind::Linear(ColormapSpace::Srgb);

fn parse(s: &str, kind: JsonKind) -> CustomColormap {
    CustomColormap::from_json(s, kind).unwrap_or_else(|e| panic!("{s}: {e}"))
}

fn kind_of(s: &str, kind: JsonKind) -> ColormapErrorKind {
    CustomColormap::from_json(s, kind).unwrap_err().kind()
}

#[test]
fn objects_are_discrete_and_arrays_are_intervals() {
    let json = r##"{"-1":[1,2,3,255],"10":[0,100,0,255],"80":[0,100,200,255],"300":"#ff880080"}"##;
    let cmap = parse(json, JsonKind::Discrete);
    assert_eq!(cmap.color_at(-1.0), [1, 2, 3, 255]);
    assert_eq!(cmap.color_at(10.0), [0, 100, 0, 255]);
    assert_eq!(cmap.color_at(80.0), [0, 100, 200, 255]);
    assert_eq!(cmap.color_at(300.0), [255, 136, 0, 128]);
    assert_eq!(cmap.color_at(99.0), [0; 4]);
    assert_eq!(cmap.color_at(0.75), [0; 4]);
    assert_eq!(
        parse(json, JsonKind::Discrete),
        CustomColormap::discrete([
            (-1, [1, 2, 3, 255]),
            (10, [0, 100, 0, 255]),
            (80, [0, 100, 200, 255]),
            (300, [255, 136, 0, 128]),
        ])
        .unwrap(),
        "JSON and code constructors agree"
    );

    let intervals = parse(
        r##"[[[0,100],[0,0,255,255]],[[100,500],"#00ff00"]]"##,
        LINEAR,
    );
    assert!(matches!(intervals.view(), ColormapView::Intervals(_)));
    assert_eq!(intervals.color_at(-0.1), [0; 4]);
    assert_eq!(intervals.color_at(0.0), [0, 0, 255, 255]);
    assert_eq!(intervals.color_at(99.9), [0, 0, 255, 255]);
    assert_eq!(intervals.color_at(100.0), [0, 255, 0, 255]);
    assert_eq!(intervals.color_at(500.0), [0; 4]);
}

#[test]
fn linear_objects_interpolate_in_the_requested_space() {
    let json = r##"{"0":"#0000ff","255":"#ff0000"}"##;
    let cmap = parse(json, LINEAR);
    assert_eq!(cmap.color_at(0.0), [0, 0, 255, 255]);
    assert_eq!(cmap.color_at(255.0), [255, 0, 0, 255]);
    assert_eq!(cmap.color_at(127.5), [128, 0, 128, 255]);

    let oklab = parse(json, JsonKind::Linear(ColormapSpace::Oklab));
    assert!(matches!(
        oklab.view(),
        ColormapView::Linear {
            space: ColormapSpace::Oklab,
            ..
        }
    ));
    assert_ne!(oklab.color_at(127.5), cmap.color_at(127.5));

    let extreme = parse(r##"{"-3e38":"#000000","3e38":"#ffffff"}"##, LINEAR);
    assert_eq!(extreme.color_at(0.0), [128, 128, 128, 255]);
}

#[test]
fn empty_documents_are_the_empty_kind() {
    for (text, kind) in [
        ("{}", JsonKind::Discrete),
        ("{ }", LINEAR),
        ("[]", JsonKind::Discrete),
    ] {
        assert_eq!(kind_of(text, kind), ColormapErrorKind::Empty, "{text}");
    }
}

#[test]
fn malformed_documents_and_entries_are_rejected() {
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
    ] {
        assert_eq!(
            kind_of(bad, JsonKind::Discrete),
            ColormapErrorKind::InvalidEntry,
            "{bad}"
        );
        assert_eq!(
            kind_of(bad, LINEAR),
            ColormapErrorKind::InvalidEntry,
            "{bad}"
        );
    }
    for bad in ["42", "null", r#""viridis""#, "{", "not json"] {
        assert_eq!(
            kind_of(bad, JsonKind::Discrete),
            ColormapErrorKind::InvalidJson,
            "{bad}"
        );
        assert_eq!(
            kind_of(bad, LINEAR),
            ColormapErrorKind::InvalidJson,
            "{bad}"
        );
    }
    for bad in [
        r##"{"NaN":"#ff0000"}"##,
        r##"{"inf":"#ff0000"}"##,
        r##"{"1.5x":"#f00"}"##,
    ] {
        assert_eq!(
            kind_of(bad, LINEAR),
            ColormapErrorKind::InvalidEntry,
            "{bad}"
        );
    }
    assert_eq!(
        kind_of(r##"{"1.5":"#f00"}"##, JsonKind::Discrete),
        ColormapErrorKind::InvalidEntry,
        "discrete keys are integers"
    );
    for bad in [
        r#"[1]"#,
        r#"[[[0,1]]]"#,
        r#"[[[0],[1,2,3]]]"#,
        r#"[[["a",1],[1,2,3]]]"#,
        r#"[[[0,1],"zz"]]"#,
    ] {
        assert_eq!(
            kind_of(bad, JsonKind::Discrete),
            ColormapErrorKind::InvalidEntry,
            "{bad}"
        );
    }
    // Long keys are shortened in messages.
    let long_key = format!(r#"{{"{}":"zz"}}"#, "k".repeat(5000));
    let err = CustomColormap::from_json(&long_key, JsonKind::Discrete).unwrap_err();
    assert!(err.message().len() < 300, "{}", err.message().len());
}

#[test]
fn every_colour_form_parses() {
    let discrete = parse(
        r##"{"1":[10,20,30],"2":"#112233","3":"#11223344","4":"#f0a","5":"#f0a8","6":"0f8","7":[255.0,0.0,128.0],"8":[10.0,20,30.0,255.0]," 9 ":" #010203 "}"##,
        JsonKind::Discrete,
    );
    assert_eq!(discrete.color_at(1.0), [10, 20, 30, 255]);
    assert_eq!(discrete.color_at(2.0), [0x11, 0x22, 0x33, 255]);
    assert_eq!(discrete.color_at(3.0), [0x11, 0x22, 0x33, 0x44]);
    assert_eq!(discrete.color_at(4.0), [0xff, 0x00, 0xaa, 255]);
    assert_eq!(discrete.color_at(5.0), [0xff, 0x00, 0xaa, 0x88]);
    assert_eq!(discrete.color_at(6.0), [0x00, 0xff, 0x88, 255]);
    assert_eq!(discrete.color_at(7.0), [255, 0, 128, 255]);
    assert_eq!(discrete.color_at(8.0), [10, 20, 30, 255]);
    assert_eq!(discrete.color_at(9.0), [1, 2, 3, 255]);
}

#[test]
fn interval_bounds_keep_f64_sentinels() {
    let interval = parse(
        r##"[[[-1e308,0],"#00f"],[[0,10],[10.0,20.0,30.0]],[[10,1.7976931348623157e308],"#f008"]]"##,
        JsonKind::Discrete,
    );
    assert_eq!(interval.color_at(-1e300), [0, 0, 255, 255]);
    assert_eq!(interval.color_at(f64::from(f32::MIN)), [0, 0, 255, 255]);
    assert_eq!(interval.color_at(5.0), [10, 20, 30, 255]);
    assert_eq!(interval.color_at(1e300), [255, 0, 0, 0x88]);
    assert_eq!(interval.color_at(-f64::MAX), [0; 4], "below -1e308");
}

#[test]
fn size_and_entry_limits_are_typed() {
    let huge = format!(
        r#"{{"0":[0,0,0,255]{}}}"#,
        " ".repeat(CustomColormap::MAX_JSON_BYTES)
    );
    assert_eq!(
        kind_of(&huge, JsonKind::Discrete),
        ColormapErrorKind::TooLarge
    );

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
    for kind in [JsonKind::Discrete, LINEAR] {
        assert!(CustomColormap::from_json(&object(n), kind).is_ok());
        assert_eq!(
            kind_of(&object(n + 1), kind),
            ColormapErrorKind::TooManyEntries
        );
    }
    assert!(CustomColormap::from_json(&intervals(n), JsonKind::Discrete).is_ok());
    assert_eq!(
        kind_of(&intervals(n + 1), JsonKind::Discrete),
        ColormapErrorKind::TooManyEntries
    );

    // Pre-decoded JSON goes through the same entry cap.
    let val: serde_json::Value = serde_json::from_str(&intervals(n + 1)).unwrap();
    let err = CustomColormap::from_json_value(&val, JsonKind::Discrete).unwrap_err();
    assert_eq!(err.kind(), ColormapErrorKind::TooManyEntries);
}

#[test]
fn a_byte_keyed_document_is_a_byte_lut() {
    let cmap = parse(r##"{"0":"#000","255":"#fff"}"##, JsonKind::Discrete);
    let lut = cmap.as_byte_lut().expect("keys within 0..=255");
    assert_eq!(lut.rgba_at(255), [255; 4]);
    assert_eq!(lut.rgba_at(128), [0; 4]);
    assert!(
        parse(r##"{"256":"#fff"}"##, JsonKind::Discrete)
            .as_byte_lut()
            .is_none()
    );
}

#[test]
fn duplicate_and_equivalent_keys_follow_json_source_order() {
    // Discrete: "01" sorts before "1" lexicographically, so BTreeMap previously gave red.
    let d1 = parse(r##"{"1":"#ff0000","01":"#0000ff"}"##, JsonKind::Discrete);
    assert_eq!(d1.color_at(1.0), [0, 0, 255, 255]);
    let d2 = parse(r##"{"01":"#0000ff","1":"#ff0000"}"##, JsonKind::Discrete);
    assert_eq!(d2.color_at(1.0), [255, 0, 0, 255]);
    // Exact duplicate keys and whitespace-padded spellings also use source-order last-wins.
    let d3 = parse(
        r##"{"1":"#ff0000"," 1 ":"#00ff00","1":"#0000ff"}"##,
        JsonKind::Discrete,
    );
    assert_eq!(d3.color_at(1.0), [0, 0, 255, 255]);

    // Linear: "1" sorts before "1.0" lexicographically.
    let l1 = parse(r##"{"1.0":"#ff0000","1":"#0000ff"}"##, LINEAR);
    assert_eq!(l1.color_at(1.0), [0, 0, 255, 255]);
    let l2 = parse(r##"{"1":"#0000ff","1.0":"#ff0000"}"##, LINEAR);
    assert_eq!(l2.color_at(1.0), [255, 0, 0, 255]);
    // -0.0 and 0.0 normalize to the same stop; last in source order wins.
    let l3 = parse(r##"{"0":"#ff0000","-0.0":"#00ff00"}"##, LINEAR);
    assert_eq!(l3.color_at(0.0), [0, 255, 0, 255]);
    let l4 = parse(r##"{"-0.0":"#00ff00","0":"#ff0000"}"##, LINEAR);
    assert_eq!(l4.color_at(0.0), [255, 0, 0, 255]);

    // Earlier invalid duplicate entries are still rejected rather than silently overwritten.
    assert_eq!(
        kind_of(r##"{"1":"invalid","1":"#ffffff"}"##, JsonKind::Discrete),
        ColormapErrorKind::InvalidEntry
    );

    // Scalar floats, trailing tokens, and malformed syntax past MAX_ENTRIES are InvalidJson.
    for bad in ["1.5", r##"{"1":"#fff"} trailing"##] {
        assert_eq!(
            kind_of(bad, JsonKind::Discrete),
            ColormapErrorKind::InvalidJson,
            "{bad}"
        );
    }
    let n = CustomColormap::MAX_ENTRIES;
    let dup_over_limit = format!("{{{}}}", vec![r##""1":"#fff""##; n + 1].join(","));
    assert_eq!(
        kind_of(&dup_over_limit, JsonKind::Discrete),
        ColormapErrorKind::TooManyEntries
    );
    let malformed_past_limit = format!(
        "{{{},{}}}",
        vec![r##""1":"#fff""##; n].join(","),
        r#""1": bad"#
    );
    assert_eq!(
        kind_of(&malformed_past_limit, JsonKind::Discrete),
        ColormapErrorKind::InvalidJson
    );
}

#[test]
fn json_interval_lower_bound_roundtrips_without_double_rounding_44() {
    let lo = "0.17099999999999999".parse::<f64>().unwrap();
    let cmap = CustomColormap::from_json(
        r##"[[[0.17099999999999999,1],"#ff0000"]]"##,
        JsonKind::Discrete,
    )
    .unwrap();
    assert_eq!(cmap.color_at(lo), [255, 0, 0, 255]);
}

#[test]
fn json_intervals_accept_infinity_and_overflowing_bounds_65() {
    let expected = CustomColormap::intervals([
        (f64::NEG_INFINITY, 0.0, [0, 0, 255, 255]),
        (0.0, f64::INFINITY, [255, 0, 0, 255]),
    ])
    .unwrap();

    for doc in [
        r##"[[[-Infinity,0],"#00f"],[[0,Infinity],"#f00"]]"##,
        r##"[[[-1e999,0],"#00f"],[[0,1e999],"#f00"]]"##,
        r##"[ [ [ -Infinity , 0 ] , "#00f" ] , [ [ 0 , 1.5E+400 ] , "#f00" ] ]"##,
    ] {
        let cmap = parse(doc, JsonKind::Discrete);
        assert_eq!(cmap, expected, "{doc}");
        assert_eq!(cmap.color_at(f64::NEG_INFINITY), [0, 0, 255, 255], "{doc}");
        assert_eq!(cmap.color_at(-1e300), [0, 0, 255, 255], "{doc}");
        assert_eq!(cmap.color_at(0.0), [255, 0, 0, 255], "{doc}");
        assert_eq!(cmap.color_at(1e300), [255, 0, 0, 255], "{doc}");
        assert_eq!(cmap.color_at(f64::INFINITY), [0; 4], "{doc}");
        assert_eq!(cmap.color_at(f64::NAN), [0; 4], "{doc}");
    }

    let all = parse(r##"[[[-Infinity,Infinity],"#0f0"]]"##, JsonKind::Discrete);
    assert_eq!(all.color_at(-1e300), [0, 255, 0, 255]);
    assert_eq!(all.color_at(1e300), [0, 255, 0, 255]);

    // Invalid ordering, sentinel forgery, stringified Infinity, or Infinity in colour channels
    // must still be rejected as InvalidEntry.
    for bad in [
        r##"[[[Infinity,-Infinity],"#00f"]]"##,
        r##"[[[Infinity,Infinity],"#00f"]]"##,
        r##"[[[0,1],[Infinity,0,0]]]"##,
        r##"[[["Infinity",0],"#00f"]]"##,
        r##"[[["-Infinity",Infinity],"#00f"]]"##,
        r##"[[[{"__cmaps_inf":1},Infinity],"#00f"]]"##,
        r##"[[[0,1e-999],"#00f"]]"##,
    ] {
        assert_eq!(
            kind_of(bad, JsonKind::Discrete),
            ColormapErrorKind::InvalidEntry,
            "{bad}"
        );
    }

    // Malformed non-JSON tokens and bare scalars must still be rejected as InvalidJson.
    for bad in [
        "Infinity",
        "-Infinity",
        "1e999",
        r##"[[[+Infinity,0],"#00f"]]"##,
        r##"[[[infinity,0],"#00f"]]"##,
        r##"[[[Infinityx,0],"#00f"]]"##,
        r##"[[[01e999,0],"#00f"]]"##,
        r##"[[[1e999x,0],"#00f"]]"##,
        r##"[[[NaN,0],"#00f"]]"##,
        r##"[[[-Infinity,0],"#00f"]"##,
    ] {
        assert_eq!(
            kind_of(bad, JsonKind::Discrete),
            ColormapErrorKind::InvalidJson,
            "{bad}"
        );
    }
}
