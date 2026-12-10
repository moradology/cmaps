# `cmaps`

**211 `rio-tiler` / matplotlib colormaps as precomputed 256-entry RGBA lookup tables, plus `rio-color` formulas and OKLab blending.** Pure Rust, `#![forbid(unsafe_code)]`, builds for `wasm32-unknown-unknown`. Extracted from [cogzilla](https://github.com/moradology/cogzilla).

Not yet published to crates.io.

## What it does

- **212 named colormaps (`ColormapName`)**: a fieldless enum (`ColormapName::Viridis`, `ColormapName::RdbuR`, …) covering the 211 `rio-tiler` / TiTiler names, including `_r` reversed variants, plus `Grayscale` for the identity ramp. Parsing trims, ignores case and accepts the aliases `grey` and `ndvi`; `name.as_str().parse() == Ok(name)` for every variant. `lut()` returns a static 64-byte-aligned `ColormapLut` with read-only RGBA and RGB views and a `NodataPalette` for indexed PNGs. Lookups do not allocate.
- **Custom colormaps (`CustomColormap`)**: discrete, linear (sRGB or OKLab) and interval maps, built from code (`discrete`, `linear`, `intervals`, `from_rgba_palette`) or, with the `json` feature, from TiTiler-style JSON (`from_json`). Maps are a pure function of a key (`color_at`); `Rescale` maps values into `0..=255` when you want rio-tiler's rescaled lookup.
- **Color formulas (`ColorFormula`)**: parses and applies `rio-color` strings (`Gamma`, `Sigmoidal`, `Saturation`), fused into three 256-byte LUTs and matching rio-tiler byte for byte. Works on single pixels or typed `[[u8; 3]]` / `[[u8; 4]]` slices.
- **OKLab (`oklab`)**: `srgb_to_oklab`, `oklab_to_srgb`, `lerp_oklab_rgba`, and `LightnessPlan` for relighting a colour at fixed chroma.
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
    let formula = ColorFormula::parse("Gamma RGB 1.5 Sigmoidal RGB 10 0.35 Saturation 1.2")?;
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
- **MSRV:** Rust 1.88. CI covers x86_64 and aarch64 Linux plus `wasm32-unknown-unknown` with and without default features.
- **License review pending:** the code is MIT, but the palette values derive from upstream projects (`matplotlib`, `cmocean`, ColorBrewer, `rio-tiler`). See [PROVENANCE.md](PROVENANCE.md)—several palettes still need upstream attribution verification before any public crates.io release.

## License

`MIT AND BSD-3-Clause AND Apache-2.0` — Rust code is [MIT](LICENSE); embedded palette data and test-vector attributions are in [NOTICE](NOTICE) and [PROVENANCE.md](PROVENANCE.md), with full upstream license texts in [LICENSES/](LICENSES/). `scripts/gen_colormaps.py --verify` reproduces the palette table from the pinned `rio-tiler` release.

## Fuzzing

`fuzz/` holds [`cargo-fuzz`](https://github.com/rust-fuzz/cargo-fuzz) targets (not published with the crate):

- `custom_map` — JSON and structured `CustomColormap` inputs; checks no panics, size caps, representation invariants, string/pre-decoded JSON agreement, weights in `[0, 1]`, monotone ramps, and agreement with f64 / brute-force references.
- `formula_buffer` — `ColorFormula::apply_rgb` / `apply_rgba` equal per-pixel `apply` for any buffer length, alpha mode, and formula, and the single-pass form agrees with `apply`.

```sh
cargo +nightly fuzz run custom_map
```
