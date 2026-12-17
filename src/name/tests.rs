use super::*;

#[test]
fn catalog_names_are_sorted_unique_and_match_all() {
    assert_eq!(CATALOG_NAMES.len(), ColormapName::CATALOG.len());
    assert!(CATALOG_NAMES.windows(2).all(|w| w[0] < w[1]));

    #[cfg(feature = "catalog")]
    {
        assert_eq!(ColormapName::CATALOG.len(), 211);
        assert_eq!(ColormapName::ALL.len(), 212);
    }
    assert_eq!(ColormapName::ALL[0], ColormapName::Grayscale);
    assert_eq!(&ColormapName::ALL[1..], ColormapName::CATALOG);
    assert!(ColormapName::ALL.windows(2).all(|w| w[0] < w[1]));
    for (i, name) in ColormapName::ALL.iter().enumerate() {
        assert_eq!(*name as usize, i, "ALL is in discriminant order");
        assert_eq!(name.as_ref(), name.as_str());
    }
}

#[test]
fn display_from_str_round_trips_for_every_name() {
    for &name in ColormapName::ALL {
        assert_eq!(name.as_str().parse::<ColormapName>(), Ok(name));
        assert_eq!(name.to_string(), name.as_str());
        assert_eq!(
            format!(" {} ", name.as_str().to_ascii_uppercase()).parse::<ColormapName>(),
            Ok(name),
            "trimmed and case-insensitive"
        );
    }
    assert_eq!(ColormapName::Grayscale.as_str(), "grayscale");
    #[cfg(feature = "core")]
    assert_eq!(ColormapName::Viridis.as_str(), "viridis");
    #[cfg(feature = "colorbrewer")]
    assert_eq!(ColormapName::YlorrdR.as_str(), "ylorrd_r");
    #[cfg(feature = "matplotlib")]
    assert_eq!(ColormapName::Gnuplot2R.as_str(), "gnuplot2_r");
}

#[test]
#[cfg(feature = "catalog")]
fn aliases_resolve_to_catalog_entries() {
    assert_eq!("grey".parse(), Ok(ColormapName::Gray));
    assert_eq!("grey".parse::<ColormapName>(), Ok(ColormapName::Gray));
    assert_eq!(ColormapName::Grey, ColormapName::Gray);
    assert_eq!("ndvi".parse(), Ok(ColormapName::Rdylgn));
    assert_eq!(ColormapName::Ndvi, ColormapName::Rdylgn);
    // Aliases are spellings, not variants: they display as their target.
    assert_eq!(ColormapName::Grey.to_string(), "gray");
    assert_eq!(ColormapName::Ndvi.to_string(), "rdylgn");
}

#[test]
fn unknown_names_are_typed_errors() {
    for bad in ["", "unknown", "viridis_rr", "gray scale"] {
        let err = bad.parse::<ColormapName>().unwrap_err();
        assert_eq!(err.kind(), ColormapErrorKind::UnknownName, "{bad}");
    }
    let long = "x".repeat(10_000);
    let err = long.parse::<ColormapName>().unwrap_err();
    assert!(
        err.message().len() < 300,
        "long input is not echoed in full"
    );
}

#[test]
#[cfg(feature = "core")]
fn grayscale_is_the_identity_ramp_and_distinct_from_matplotlib_gray() {
    let lut = ColormapName::Grayscale.lut();
    for level in 0..=255u8 {
        assert_eq!(
            lut.rgb_table()[usize::from(level)],
            [level; 3],
            "grey {level}"
        );
        assert_eq!(
            lut.rgba_at(level),
            [level, level, level, 255],
            "grey {level}"
        );
    }
    let gray = ColormapName::Gray.lut();
    assert_eq!(gray.rgb_table()[33], [32; 3]);
    assert_ne!(gray, lut);
}

#[test]
fn luts_are_static_and_named_correctly() {
    for &name in ColormapName::ALL {
        assert!(std::ptr::eq(name.lut(), name.lut()), "{name}");
    }
    #[cfg(feature = "core")]
    {
        let (fwd, rev) = (ColormapName::Viridis.lut(), ColormapName::ViridisR.lut());
        for i in 0..=255u8 {
            assert_eq!(fwd.rgba_at(i), rev.rgba_at(255 - i));
        }
        // viridis starts dark purple and ends yellow.
        assert_eq!(fwd.rgba_at(0), [68, 1, 84, 255]);
        assert_eq!(fwd.rgba_at(255), [253, 231, 36, 255]);
    }
}

#[test]
fn lookup_buffer_fits_every_spelling_and_rejects_oversized_inputs() {
    let names = ColormapName::ALL.iter().map(|&n| (n.as_str(), n));
    for (s, expected) in names.chain(ALIASES.iter().copied()) {
        assert!(s.len() <= MAX_NAME_LEN, "{s}");
        assert_eq!(
            ColormapName::lookup(&s.to_ascii_uppercase()),
            Some(expected)
        );
    }
    for input in [
        "twilight_shifted_rx".to_owned(),
        "X".repeat(2 * 1024 * 1024),
    ] {
        assert_eq!(ColormapName::lookup(&input), None);
        let err = input.parse::<ColormapName>().unwrap_err();
        assert_eq!(err.kind(), ColormapErrorKind::UnknownName);
        assert!(err.to_string().len() < 256);
    }
}

#[test]
fn static_rgba_views_share_storage_and_match_cpu_luts() {
    for &name in ColormapName::ALL {
        let table: &'static [[u8; 4]; 256] = name.static_rgba_table();
        let bytes: &'static [u8; 1024] = name.static_rgba_bytes();
        let named = ColormapName::static_rgba_by_name(name.as_str()).unwrap();
        assert!(std::ptr::eq(table, named));
        assert_eq!(bytes.as_ptr(), table[0].as_ptr());
        assert_eq!(bytes.len(), 1024);
        assert_eq!(table, name.lut().rgba_table(), "{name}");
        for (pixel, chunk) in table.iter().zip(bytes.as_chunks::<4>().0) {
            assert_eq!(pixel, chunk);
        }
    }
    assert!(ColormapName::static_rgba_by_name("unknown").is_none());
    #[cfg(feature = "core")]
    assert!(std::ptr::eq(
        ColormapName::static_rgba_by_name(" GrEy ").unwrap(),
        ColormapName::Gray.static_rgba_table()
    ));
}
