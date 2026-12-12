# `cmaps`

**211 `rio-tiler` / matplotlib colormaps as precomputed 256-entry RGBA lookup tables, plus `rio-color` formulas and OKLab blending.** Pure Rust, `#![forbid(unsafe_code)]`, builds for `wasm32-unknown-unknown`. Extracted from [cogzilla](https://github.com/moradology/cogzilla).

Not yet published to crates.io.

## What it does

- **211 catalog colormaps + `Grayscale` (`ColormapName`)**: a fieldless enum (`ColormapName::Viridis`, `ColormapName::RdbuR`, …) with `ColormapName::CATALOG` covering the 211 `rio-tiler` / TiTiler names (including `_r` reversed variants) and `ColormapName::ALL` adding `Grayscale` (the exact `0..=255` identity ramp, distinct from matplotlib's `Gray`/`Grey`, which differs by 1 LSB in 24 entries). Parsing trims, ignores case and accepts the aliases `grey` and `ndvi`; `name.as_str().parse() == Ok(name)` for every variant. `lut()` lazily decodes only the requested colormap into a static 64-byte-aligned `ColormapLut` with single-entry (`rgba`, `rgb_at`), full-table (`rgba_u32`, `rgba_table`, `rgb`), slice (`apply_u8_to_rgba`, `apply_u8_to_rgb`), and lazy `NodataPalette` accessors.
- **Custom colormaps (`CustomColormap`)**: discrete, linear (sRGB or OKLab) and interval maps, built from code (`discrete`, `linear`, `intervals`, `from_rgba_palette`) or, with the `json` feature, from TiTiler-style JSON (`from_json` with `JsonKind::Discrete` / `JsonKind::Linear`). Duplicate keys consistently follow last-wins across all constructors. Look up raw values (`color_at`, `apply_f32`) or rescaled `0..=255` values (`color_at_rescaled`, `apply_f32_rescaled`) via `Rescale`.
- **Color formulas (`ColorFormula`)**: parses via `FromStr` or `ColorFormula::parse` (or builds programmatically via `gamma`, `sigmoidal`, `saturation`, `then`) `rio-color` operations (`Gamma`, `Sigmoidal`, `Saturation`), fused into three 256-byte LUTs and matching rio-tiler byte for byte. Works on single pixels or typed `[[u8; 3]]` / `[[u8; 4]]` slices.
- **OKLab (`oklab`)**: `srgb_to_oklab`, `oklab_to_srgb`, `lerp_oklab_rgba`, and `LightnessPlan` (with `lms_offsets()` for SIMD relighting kernels) for relighting a colour at fixed chroma.
- **Typed errors**: `ColormapError` and `ColorFormulaError` carry a `#[non_exhaustive]` kind (`UnknownName`, `Empty`, `TooLarge`, …) plus a message.

## Example

```rust
use cmaps::{ColorFormula, ColormapName, ColormapSpace, CustomColormap, Rescale, Transparent};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // A named colormap, indexed by a rescaled value.
    let lut = "viridis".parse::<ColormapName>()?.lut();
    let rescale = Rescale::new(0.0, 3000.0);
    let [r, g, b, _] = lut.rgba(rescale.to_index(2350.0));

    // A rio-color formula, on one pixel or on a whole RGBA buffer.
    let formula: ColorFormula = "Gamma RGB 1.5 Sigmoidal RGB 10 0.35 Saturation 1.2".parse()?;
    let [r, g, b] = formula.apply([r, g, b]);
    println!("#{r:02x}{g:02x}{b:02x}");
    let mut rgba = vec![0u8; 4 * 16];
    formula.apply_rgba(rgba.as_chunks_mut::<4>().0, Transparent::Skip);

    // A custom ramp, looked up by raw value.
    let ramp = CustomColormap::linear(
        [(0.0, [0, 97, 71, 255]), (3000.0, [255, 255, 255, 255])],
        ColormapSpace::Oklab,
    )?;
    let _ = ramp.color_at(1500.0);
    Ok(())
}
```

## Trade-offs & provenance

- **Binary size:** the embedded table (`colormaps_all.bin`) adds ~216 KiB of static data to your binary in exchange for zero runtime decompression (no `flate2` dependency). It sits behind the default-on `catalog` feature; build with `default-features = false` to drop it.
- **`serde_json` dependency:** only with the opt-in `json` feature (`features = ["json"]`), which provides `CustomColormap::from_json` / `from_json_value` (capped at 1 MiB and 4096 entries). Without it the crate has no dependencies.
- **MSRV:** Rust 1.88. CI covers x86_64 and aarch64 Linux plus `wasm32-unknown-unknown` with `--all-features` and `--no-default-features`.
- **License review pending:** the code is MIT, but the palette values derive from upstream projects (`matplotlib`, `cmocean`, ColorBrewer, `rio-tiler`). Before publication, review the share-alike terms for `schwarzwald` and `cfastie`, check the bivariate sources and reconcile the package metadata. See [PROVENANCE.md](PROVENANCE.md). Disabling `catalog` drops the 211 tables from the build. The source archive still ships them, and bivariate presets remain available.

## License

Rust code is [MIT](LICENSE). See [NOTICE](NOTICE) and [PROVENANCE.md](PROVENANCE.md) for data and test-vector credits, [LICENSES/](LICENSES/) for upstream texts and [#8](https://github.com/moradology/cmaps/issues/8) for the pending package license review. `scripts/gen_colormaps.py --verify` reproduces the palette table from the pinned `rio-tiler` release.

## Fuzzing

`fuzz/` holds [`cargo-fuzz`](https://github.com/rust-fuzz/cargo-fuzz) targets (not published with the crate):

- `custom_map` — JSON and structured `CustomColormap` inputs; checks no panics, size caps, representation invariants, string/pre-decoded JSON agreement, weights in `[0, 1]`, monotone ramps, and agreement with f64 / brute-force references.
- `formula_buffer` — `ColorFormula::apply_rgb` / `apply_rgba` equal per-pixel `apply` for any buffer length, alpha mode, and formula, and the single-pass form agrees with `apply`.

```sh
cargo +nightly fuzz run custom_map
```

## Release verification

Run the [oracle workflow](https://github.com/moradology/cmaps/actions/workflows/oracle.yml)
manually on the candidate revision before tagging. Require a successful
**Verify release candidate** job on that same commit and its `v*` tag before
publishing. The job requires the independent comparison to pass and runs
`cargo publish --dry-run`. It does not publish.

Keep reference versions pinned and inputs reproducible. When updating a
reference, review fixture differences and document any tolerance or intentional
deviation alongside the comparison.
