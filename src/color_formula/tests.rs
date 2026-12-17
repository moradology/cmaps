use super::*;

#[test]
fn space_separated_and_ordered_saturation_and_channel_validation() {
    // Space-separated rio-color formula must match comma-separated
    let f_space = "Gamma RGB 2.0 Saturation 0.0 Sigmoidal RGB 5 0.5"
        .parse::<ColorFormula>()
        .unwrap();
    let f_comma = "Gamma RGB 2.0, Saturation 0.0, Sigmoidal RGB 5 0.5"
        .parse::<ColorFormula>()
        .unwrap();
    assert_eq!(f_space, f_comma);
    assert_eq!(f_space.apply([200, 100, 50]), f_comma.apply([200, 100, 50]));

    // Ordering: Saturation 0.0 -> Gamma R 2.0 must produce R != G (unlike Gamma first then Saturation 0.0)
    let sat_then_gamma = "Saturation 0.0 Gamma R 2.0"
        .parse::<ColorFormula>()
        .unwrap();
    let [r1, g1, b1] = sat_then_gamma.apply([200, 100, 50]);
    assert!(
        r1 > g1 && g1 == b1,
        "expected red boosted after desaturate, got ({r1},{g1},{b1})"
    );

    // Negative sigmoidal contrast is valid (reduces contrast)
    assert!("Sigmoidal RGB -5 0.5".parse::<ColorFormula>().is_ok());
}

#[test]
fn errors_carry_a_kind() {
    let kind = |s: &str| s.parse::<ColorFormula>().unwrap_err().kind();
    assert_eq!(kind("Gamma XYZ 1.5"), ColorFormulaErrorKind::BadArgument);
    assert_eq!(kind("Gamma RGB"), ColorFormulaErrorKind::BadArgument);
    assert_eq!(kind("Gamma RGB x"), ColorFormulaErrorKind::BadArgument);
    assert_eq!(kind("Gamma RGB 0"), ColorFormulaErrorKind::BadArgument);
    assert_eq!(kind("Sigmoidal RGB 10"), ColorFormulaErrorKind::BadArgument);
    assert_eq!(kind("Saturation NaN"), ColorFormulaErrorKind::BadArgument);
    assert_eq!(kind("Saturation inf"), ColorFormulaErrorKind::BadArgument);
    assert_eq!(kind("Contrast RGB 2"), ColorFormulaErrorKind::UnknownOp);
    let long = "Gamma RGB 1.5 ".repeat(200);
    assert_eq!(kind(&long), ColorFormulaErrorKind::TooLong);
    let stages = "Saturation 1 ".repeat(ColorFormula::MAX_STAGES + 1);
    assert_eq!(kind(&stages), ColorFormulaErrorKind::TooManyStages);
    let stages = "Saturation 1 ".repeat(ColorFormula::MAX_STAGES);
    assert!(stages.parse::<ColorFormula>().is_ok());
}

#[test]
fn single_pass_shapes() {
    let identity = "".parse::<ColorFormula>().unwrap();
    let pass = identity.as_single_pass().unwrap();
    assert!(pass.luts.is_none() && pass.saturation.is_none());
    assert_eq!(identity.apply([1, 2, 3]), [1, 2, 3]);

    let f = "Gamma R 2 Saturation 1.5".parse::<ColorFormula>().unwrap();
    let pass = f.as_single_pass().unwrap();
    let [r, g, _] = pass.luts.unwrap();
    let gamma_only = "Gamma R 2".parse::<ColorFormula>().unwrap();
    assert_eq!(r[64], gamma_only.apply([64, 0, 0])[0]);
    assert_eq!(g[64], 64);
    assert_eq!(pass.saturation, Some(1.5));

    assert!(
        "Saturation 1.5 Gamma R 2"
            .parse::<ColorFormula>()
            .unwrap()
            .as_single_pass()
            .is_none()
    );
}

#[test]
fn typed_buffers_match_per_pixel_apply() {
    for text in [
        "",
        "Gamma RGB 1.7",
        "Saturation 1.4",
        "Gamma RGB 1.5 Sigmoidal RGB 10 0.35 Saturation 1.2",
        "Gamma G 1.2 Saturation 1.3 Sigmoidal RB 8 0.4",
    ] {
        let f = text.parse::<ColorFormula>().unwrap();
        let mut bytes: Vec<u8> = (0..=255u8).cycle().step_by(7).take(4 * 50).collect();
        // Some transparent pixels.
        bytes[3] = 0;
        bytes[43] = 0;

        let mut rgb = bytes.clone();
        f.apply_rgb(rgb.as_chunks_mut::<3>().0);
        for (got, src) in rgb.as_chunks::<3>().0.iter().zip(bytes.as_chunks::<3>().0) {
            assert_eq!(*got, f.apply(*src), "{text}");
        }
        // The trailing partial pixel (200 % 3 = 2 bytes) is the caller's, untouched.
        assert_eq!(rgb[198..], bytes[198..]);

        for transparent in [Transparent::Skip, Transparent::Process] {
            let mut rgba = bytes.clone();
            f.apply_rgba(rgba.as_chunks_mut::<4>().0, transparent);
            for (got, src) in rgba.as_chunks::<4>().0.iter().zip(bytes.as_chunks::<4>().0) {
                let want = if src[3] == 0 && transparent == Transparent::Skip {
                    [src[0], src[1], src[2]]
                } else {
                    f.apply([src[0], src[1], src[2]])
                };
                assert_eq!(got[..3], want, "{text} {transparent:?}");
                assert_eq!(got[3], src[3], "alpha untouched");
            }
        }
    }
}

#[test]
fn single_pass_declines_saturation_that_overflows_f32() {
    let f = "Saturation 1e40".parse::<ColorFormula>().unwrap();
    assert!(f.as_single_pass().is_none());
    let f = "Gamma RGB 1.5 Saturation 1e40"
        .parse::<ColorFormula>()
        .unwrap();
    assert!(f.as_single_pass().is_none());
    let f = "Saturation 1.5".parse::<ColorFormula>().unwrap();
    assert_eq!(f.as_single_pass().unwrap().saturation, Some(1.5));
}

#[test]
fn from_str_default_and_programmatic_constructors_match_parse() {
    let id = ColorFormula::default();
    assert!(id.is_identity());
    assert_eq!(id, ColorFormula::identity());
    assert_eq!(id, "".parse::<ColorFormula>().unwrap());

    let parsed: ColorFormula = "Gamma RGB 1.5 Sigmoidal R 10 0.35 Saturation 1.2"
        .parse()
        .unwrap();
    assert!(!parsed.is_identity());
    let built = ColorFormula::gamma(Channels::RGB, 1.5)
        .unwrap()
        .then(ColorFormula::sigmoidal(Channels::R, 10.0, 0.35).unwrap())
        .unwrap()
        .then(ColorFormula::saturation(1.2).unwrap())
        .unwrap();
    assert_eq!(built, parsed);
    assert!(built.as_single_pass().is_some());

    // No-op / empty channels produce identity.
    assert!(
        ColorFormula::gamma(Channels::NONE, 1.5)
            .unwrap()
            .is_identity()
    );
    assert!(
        ColorFormula::sigmoidal(Channels::RGB, 0.0, 0.5)
            .unwrap()
            .is_identity()
    );

    // Invalid programmatic arguments return BadArgument.
    assert_eq!(
        ColorFormula::gamma(Channels::RGB, 0.0).unwrap_err().kind(),
        ColorFormulaErrorKind::BadArgument
    );
    assert_eq!(
        ColorFormula::sigmoidal(Channels::RGB, 5.0, 1.5)
            .unwrap_err()
            .kind(),
        ColorFormulaErrorKind::BadArgument
    );
    assert_eq!(
        ColorFormula::saturation(f64::NAN).unwrap_err().kind(),
        ColorFormulaErrorKind::BadArgument
    );
    assert_eq!(
        ColorFormula::saturation(f64::NEG_INFINITY)
            .unwrap_err()
            .kind(),
        ColorFormulaErrorKind::BadArgument
    );
    assert_eq!(
        ColorFormula::saturation(-1.0).unwrap(),
        "Saturation -1".parse::<ColorFormula>().unwrap()
    );

    // Stage limit enforced on `then`.
    let mut acc = ColorFormula::identity();
    for _ in 0..ColorFormula::MAX_STAGES {
        acc = acc.then(ColorFormula::saturation(1.0).unwrap()).unwrap();
    }
    assert_eq!(
        acc.then(ColorFormula::saturation(1.0).unwrap())
            .unwrap_err()
            .kind(),
        ColorFormulaErrorKind::TooManyStages
    );
}

#[test]
fn negative_sigmoidal_extreme_contrast_matches_color_operations_endpoints() {
    for contrast in [-80.0, -100.0, -1000.0] {
        let f = ColorFormula::sigmoidal(Channels::RGB, contrast, 0.5).unwrap();
        assert_eq!(f.apply([0, 0, 0]), [0, 0, 0], "contrast={contrast} at 0");
        assert_eq!(
            f.apply([255, 255, 255]),
            [0, 0, 0],
            "contrast={contrast} at 255"
        );
        // Interior bytes remain finite and monotonically non-decreasing.
        let mut prev = f.apply([1, 1, 1])[0];
        assert!(prev > 0, "contrast={contrast} interior byte 1");
        for b in 2..=254u8 {
            let cur = f.apply([b, b, b])[0];
            assert!(cur >= prev, "contrast={contrast} non-monotonic at {b}");
            prev = cur;
        }
    }

    // Moderate negative contrast keeps finite endpoint 255 -> 255.
    for contrast in [-5.0, -20.0, -50.0] {
        let f = ColorFormula::sigmoidal(Channels::RGB, contrast, 0.5).unwrap();
        assert_eq!(
            f.apply([255, 255, 255]),
            [255, 255, 255],
            "moderate contrast={contrast} at 255"
        );
    }
}

#[test]
fn channels_compose_and_convert() {
    assert_eq!(
        Channels::R | Channels::B,
        Channels::from([true, false, true])
    );
    assert_eq!(Channels::R | Channels::G | Channels::B, Channels::RGB);
    assert_eq!(<[bool; 3]>::from(Channels::G), [false, true, false]);
    assert!(Channels::NONE.is_empty() && !Channels::B.is_empty());
    let mut c = Channels::R;
    c |= Channels::G;
    assert_eq!(c, Channels::R | Channels::G);
}

#[test]
fn named_channels_match_combinations() {
    assert_eq!(
        ColorFormula::gamma(Channels::RGB, 1.5).unwrap(),
        ColorFormula::gamma(Channels::RG | Channels::GB, 1.5).unwrap()
    );
    assert_eq!(
        ColorFormula::sigmoidal(Channels::R | Channels::B, 5.0, 0.5).unwrap(),
        ColorFormula::sigmoidal(Channels::RB, 5.0, 0.5).unwrap()
    );
    assert!(
        ColorFormula::gamma(Channels::NONE, 1.5)
            .unwrap()
            .is_identity()
    );
}

#[test]
fn negative_saturation_and_sigmoidal_bias_epsilon_match_color_operations_65() {
    let pixels = [[200, 100, 50], [50, 150, 200], [0, 0, 0], [255, 255, 255]];

    // Expected outputs recorded directly from color-operations 0.4.0.
    let cases: &[(&str, [[u8; 3]; 4])] = &[
        (
            "saturation -1",
            [[0, 147, 205], [178, 132, 81], [0, 0, 0], [255, 254, 255]],
        ),
        (
            "saturation -2",
            [[0, 164, 255], [202, 122, 0], [0, 0, 0], [255, 254, 255]],
        ),
        (
            "saturation -1e60",
            [[0, 255, 255], [255, 0, 255], [0, 0, 0], [255, 0, 255]],
        ),
        (
            "sigmoidal RGB 10 -1e-17",
            [[254, 245, 192], [192, 253, 254], [0, 0, 0], [255, 255, 255]],
        ),
        (
            "sigmoidal RGB 10 1.0000000000000002",
            [[52, 1, 0], [0, 8, 52], [0, 0, 0], [255, 255, 255]],
        ),
    ];

    for &(formula, expected) in cases {
        let f = formula.parse::<ColorFormula>().unwrap();
        for (&px, &want) in pixels.iter().zip(&expected) {
            assert_eq!(f.apply(px), want, "{formula} on {px:?}");
        }
    }

    // Programmatic constructors accept the same bounds and reject beyond epsilon.
    assert_eq!(
        ColorFormula::sigmoidal(Channels::RGB, 10.0, -1e-17).unwrap(),
        "sigmoidal RGB 10 -1e-17".parse::<ColorFormula>().unwrap()
    );
    assert_eq!(
        ColorFormula::sigmoidal(Channels::RGB, 10.0, 1.0 + f64::EPSILON).unwrap(),
        "sigmoidal RGB 10 1.0000000000000002"
            .parse::<ColorFormula>()
            .unwrap()
    );
    for bad_bias in [-1e-15, 1.0 + 2.0 * f64::EPSILON] {
        assert_eq!(
            ColorFormula::sigmoidal(Channels::RGB, 10.0, bad_bias)
                .unwrap_err()
                .kind(),
            ColorFormulaErrorKind::BadArgument,
            "bad_bias={bad_bias:e}"
        );
        assert_eq!(
            format!("sigmoidal RGB 10 {bad_bias:e}")
                .parse::<ColorFormula>()
                .unwrap_err()
                .kind(),
            ColorFormulaErrorKind::BadArgument,
            "parse bad_bias={bad_bias:e}"
        );
    }
}

#[test]
fn comma_channel_selectors() {
    let parse = |s: &str| s.parse::<ColorFormula>().unwrap();
    assert_eq!(parse("gamma r,g 2").apply([64; 3]), [127, 127, 64]);
    for (input, compact) in [
        ("gamma r,g 2", "gamma rg 2"),
        ("sigmoidal r,b 10 0.5", "sigmoidal rb 10 0.5"),
        ("gamma R,G,B 2", "gamma rgb 2"),
        ("gamma r,g,b 2", "gamma rgb 2"),
        ("gamma b,R 1.5", "gamma br 1.5"),
        ("gamma 1,2 2", "gamma rg 2"),
        ("gamma r,,g 2", "gamma rg 2"),
        ("gamma ,r 2", "gamma r 2"),
        ("gamma r, 2", "gamma r 2"),
        ("gamma rgb, 2", "gamma rgb 2"),
        (
            "gamma r,g 2, sigmoidal r,b 10 0.5",
            "gamma rg 2 sigmoidal rb 10 0.5",
        ),
        ("gamma r,g 2,saturation 1.5,", "gamma rg 2 saturation 1.5"),
        (
            "gamma,rgb,2,sigmoidal,rb,10,0.5",
            "gamma rgb 2 sigmoidal rb 10 0.5",
        ),
        ("sigmoidal rgb,10 0.5", "sigmoidal rgb 10 0.5"),
        ("sigmoidal r,2 10 0.5", "sigmoidal rg 10 0.5"),
        ("gamma rgb,2,saturation 1.5", "gamma rgb 2 saturation 1.5"),
        ("gamma r,2", "gamma r 2"),
    ] {
        assert_eq!(parse(input), parse(compact), "{input}");
    }
}

#[test]
fn invalid_comma_channel_selectors() {
    for input in [
        "gamma , 2",
        "gamma r,x 2",
        "gamma r, g 2",
        "sigmoidal r,4 10 0.5",
    ] {
        assert_eq!(
            input.parse::<ColorFormula>().unwrap_err().kind(),
            ColorFormulaErrorKind::BadArgument,
            "{input}"
        );
    }
}
