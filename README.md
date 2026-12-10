# `cmaps`

**211 `rio-tiler` / matplotlib colormaps as precomputed 256-entry RGBA lookup tables, plus `rio-color` formulas and OKLab blending.** Pure Rust, `#![forbid(unsafe_code)]`, builds for `wasm32-unknown-unknown`. Extracted from [cogzilla](https://github.com/moradology/cogzilla).

Not yet published to crates.io.

## What it does

- **211 named colormaps (`ColormapName`)**: parsed by name (matching `rio-tiler` / TiTiler names, including `_r` reversed variants and aliases `grey`, `ndvi`, plus `grayscale` for the identity ramp) into a static 64-byte-aligned `ColormapLut` (`[u32; 256]` RGBA and `[[u8; 3]; 256]` RGB). Lookups do not allocate.
- **Custom colormaps (`CustomColormap`)**: parses TiTiler-style JSON discrete, linear, and interval colormaps with sRGB or OKLab interpolation.
- **Color formulas (`ColorFormula`)**: parses and applies `rio-color` strings (`Gamma`, `Sigmoidal`, `Saturation`), fused into three 256-byte LUTs.
- **OKLab (`oklab`)**: `srgb_to_oklab`, `oklab_to_srgb`, and `lerp_oklab_rgba`.

## Example

```rust
use cmaps::{ColorFormula, ColormapName};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let lut = "viridis".parse::<ColormapName>()?.lut();
    let [r, g, b] = lut.rgb[200];

    let formula = ColorFormula::parse("Gamma RGB 1.5 Sigmoidal RGB 10 0.35 Saturation 1.2")?;
    let (r, g, b) = formula.apply_rgb(r, g, b);
    println!("#{r:02x}{g:02x}{b:02x}");
    Ok(())
}
```

## Trade-offs & provenance

- **Binary size:** the embedded table (`colormaps_all.bin`) adds ~216 KiB of static data to your binary in exchange for zero runtime decompression (no `flate2` dependency). It sits behind the default-on `catalog` feature; build with `default-features = false` to drop it.
- **`serde_json` dependency:** only with the default-on `json` feature, which provides `CustomColormap` / `ColormapLut` JSON parsing (capped at 1 MiB and 4096 entries).
- **MSRV:** Rust 1.88. CI covers x86_64 and aarch64 Linux plus `wasm32-unknown-unknown` with and without default features.
- **License review pending:** the code is MIT, but the palette values derive from upstream projects (`matplotlib`, `cmocean`, ColorBrewer, `rio-tiler`). See [PROVENANCE.md](PROVENANCE.md)—several palettes still need upstream attribution verification before any public crates.io release.

## License

`MIT AND BSD-3-Clause AND Apache-2.0` — Rust code is [MIT](LICENSE); embedded palette data and test-vector attributions are in [NOTICE](NOTICE) and [PROVENANCE.md](PROVENANCE.md), with full upstream license texts in [LICENSES/](LICENSES/). `scripts/gen_colormaps.py --verify` reproduces the palette table from the pinned `rio-tiler` release.

## Fuzzing

`fuzz/` holds [`cargo-fuzz`](https://github.com/rust-fuzz/cargo-fuzz) targets (not published with the crate):

- `custom_map` — JSON and structured `CustomColormap` inputs; checks no panics, size caps, weights in `[0, 1]`, monotone ramps, and agreement with an f64 reference.
- `formula_buffer` — `ColorFormula::apply_buffer_in_place` equals per-pixel `apply_rgb` for any buffer length and stride.

```sh
cargo +nightly fuzz run custom_map
```
