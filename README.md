# cmaps

Colormaps, color formulas and OKLab blending for raster rendering in Rust.

`cmaps` provides the 211 named colormaps used by `rio-tiler` and TiTiler as precomputed
256-entry RGBA lookup tables. It also implements custom colormaps (including TiTiler's
JSON format), `rio-color` style color formulas and 2D bivariate colormaps. It is pure Rust
with `#![forbid(unsafe_code)]`, has no dependencies by default, and builds for
`wasm32-unknown-unknown`.

Extracted from [cogzilla](https://github.com/moradology/cogzilla).

```toml
[dependencies]
cmaps = { git = "https://github.com/moradology/cmaps" }
```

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

`cargo run --example quickstart` runs a similar program.

## What's included

- **Named colormaps (`ColormapName`, `catalog` feature).** The 211 `rio-tiler`/TiTiler
  names, including `_r` reversed variants, plus `Grayscale` (an exact `0..=255` identity
  ramp). Parsing trims whitespace, ignores case and accepts the aliases `grey` and `ndvi`.
  `lut()` decodes only the requested map, once, into a static 64-byte-aligned
  `ColormapLut`. The LUT has per-entry (`rgba`, `rgb_at`), whole-table (`rgba_table`,
  `rgba_u32`, `rgb`) and slice (`apply_u8_to_rgba`, `apply_u8_to_rgb`) accessors, plus a
  lazily built `NodataPalette`.
- **Custom colormaps (`CustomColormap`).** Discrete, linear (sRGB or OKLab) and interval
  maps, built in code or, with the `json` feature, from TiTiler JSON (`from_json`). Look
  up raw values (`color_at`, `apply_f32`) or values rescaled into `0..=255` with `Rescale`.
- **Color formulas (`ColorFormula`).** Parses `rio-color` operations (`Gamma`,
  `Sigmoidal`, `Saturation`) and compiles them into per-channel LUTs. Output matches
  rio-tiler byte for byte. Applies to single pixels or `[[u8; 3]]` / `[[u8; 4]]` slices.
- **Bivariate colormaps (`Colormap2dName`, `Lut2d`).** 256 × 256 tables built from four
  corner colors in OKLab, with four presets.
- **OKLab (`oklab`).** sRGB ↔ OKLab conversion, `lerp_oklab_rgba`, and `LightnessPlan`
  for relighting a color at fixed chroma.
- **Typed errors.** `ColormapError` and `ColorFormulaError` carry a `#[non_exhaustive]`
  kind and a message.

## Features and targets

| Feature | Default | Effect |
|---------|---------|--------|
| `catalog` | yes | Embeds the 211 named colormaps (~216 KiB of static data, no runtime decompression). |
| `json` | no | Adds `CustomColormap::from_json` / `from_json_value` via `serde_json`. Inputs are capped at 1 MiB and 4096 entries. |

- With `default-features = false` the crate has no dependencies and embeds no palette
  table. Custom colormaps, formulas, bivariate presets, OKLab and `Grayscale` remain
  available.
- The crate requires `std`. It is not `no_std`.
- CI builds `wasm32-unknown-unknown` with all features and with no default features, and
  tests on x86_64 and aarch64 Linux.
- MSRV: Rust 1.88.

## License and provenance

The Rust code is [MIT](LICENSE).

The named-colormap data is not original to this crate. It comes from Matplotlib,
ColorBrewer, cmocean, rio-tiler and others, each under its own license. Two tables,
`cfastie` and `schwarzwald`, are licensed CC BY-SA 3.0, and that share-alike license
covers those two tables only. The package's SPDX expression lists every license
present:

```text
MIT AND BSD-3-Clause AND Apache-2.0 AND PSF-2.0 AND CC-BY-SA-3.0 AND LicenseRef-Yorick
```

The `catalog` feature (on by default) embeds this third-party data in your binary. If
you distribute such a binary, keep the attributions in [NOTICE](NOTICE) and the texts
in [LICENSES/](LICENSES/). Disabling `catalog` excludes all embedded third-party palette
data from the build. The four bivariate presets are built from corner colors only and
are credited in `NOTICE`. [PROVENANCE.md](PROVENANCE.md) covers every palette's source
and license and how the embedded table is verified against upstream.

## Development

```sh
cargo test --all-targets --all-features
uv run scripts/gen_colormaps.py --verify       # embedded table vs. pinned rio-tiler
uv run --python 3.12 scripts/check_palette_sources.py   # tables vs. Matplotlib/cmocean/upstream files
cargo +nightly fuzz run custom_map               # also: formula_buffer
```

The [oracle workflow](https://github.com/moradology/cmaps/actions/workflows/oracle.yml) replays recorded rio-tiler 9.4.14 and
color-operations 0.4.0 outputs against the crate. Before a release, run it manually on
the candidate commit. Its **Verify release candidate** job must pass on that commit and
its `v*` tag. The job runs `cargo publish --dry-run` and does not publish.
