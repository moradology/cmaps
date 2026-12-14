use cmaps::{Colormap2dName, ColormapLut, ColormapSpace, Rescale};
use std::hash::{BuildHasher, RandomState};

#[test]
fn names_and_spaces_follow_declaration_order() {
    const NAME: &str = Colormap2dName::BlueOrange.as_str();
    assert_eq!(NAME, "blue_orange");
    for name in Colormap2dName::ALL {
        assert_eq!(name.as_ref(), name.as_str());
    }
    let mut names = Colormap2dName::ALL;
    names.reverse();
    names.sort();
    assert_eq!(names, Colormap2dName::ALL);
    assert!(ColormapSpace::Srgb.cmp(&ColormapSpace::Oklab).is_lt());
}

#[test]
fn rescale_is_const_constructible() {
    const SCALE: Rescale = Rescale::new(-2., 5.);
    assert_eq!((SCALE.min(), SCALE.max()), (-2., 5.));
}

#[test]
fn equal_tables_hash_identically_regardless_of_lazy_caches() {
    let hashes = RandomState::new();
    let a = ColormapLut::from_fn(|i| [i, 0, 42, 255]);
    let b = a.clone();
    let palette = a.nodata_palette();
    let _ = a.rgba_table();
    assert_eq!(a, b);
    assert_eq!(hashes.hash_one(&a), hashes.hash_one(&b));
    assert_eq!(palette, b.nodata_palette());
    assert_eq!(
        hashes.hash_one(palette),
        hashes.hash_one(b.nodata_palette())
    );
    let lut = Colormap2dName::BlueOrange.lut();
    let copy = lut.clone();
    assert_eq!(lut, &copy);
    assert_eq!(hashes.hash_one(lut), hashes.hash_one(&copy));
}
