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
use cmaps::{ColorFormula, ColormapName, ColormapSpace, CustomColormap, Rescale};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let elevation = [f32::NAN, 0.0, 1500.0, 3000.0];
    let mut rgba = [[0u8; 4]; 4];
    ColormapName::Viridis.lut().apply_f32(&elevation, Rescale::new(0.0, 3000.0), [0; 4], &mut rgba);
    assert_eq!(rgba[0], [0; 4]); // NaN -> transparent nodata
    // Grading folded into the LUT: zero per-pixel cost, byte-identical output.
    let formula: ColorFormula = "Gamma RGB 1.5 Sigmoidal RGB 10 0.35".parse()?;
    let lut = ColormapName::Viridis.lut().reversed().graded(&formula);
    assert_eq!(lut.rgba(0)[3], 255);
    let ramp = CustomColormap::linear([(0.0, [0, 97, 71, 255]), (3000.0, [255; 4])], ColormapSpace::Oklab)?;
    assert_eq!(ramp.color_at(0.0), [0, 97, 71, 255]); // OKLab-blended ramp
    Ok(())
}
```

`cargo run --example quickstart` runs a similar program.

## What it does

- **Named colormaps (`ColormapName`, `catalog` feature):** the 211 `rio-tiler`/TiTiler
  maps (plus `Grayscale`) as static 256-entry `ColormapLut`s, decoded once on demand.
- **LUT algebra (`ColormapLut`):** `map`, `reversed`, `graded` and `from_fn` build new
  tables; `apply_f32` and `apply_u8_to_rgba` render slices with explicit nodata.
- **Custom colormaps (`CustomColormap`):** discrete, linear (sRGB or OKLab) and interval
  maps, in code or from TiTiler JSON (`json` feature).
- **Color formulas (`ColorFormula`):** `rio-color` operations, byte-identical to rio-tiler.
- **Bivariate colormaps (`Colormap2dName`, `Lut2d`):** 256 × 256 OKLab tables, four presets.
- **OKLab (`oklab`):** sRGB ↔ OKLab, `lerp_oklab_rgba`, `LightnessPlan`.
- **Typed errors:** `ColormapError` and `ColorFormulaError`.

## Features and targets

| Feature | Default | Effect |
|---------|---------|--------|
| `catalog` | yes | All 211 named colormaps (82,018 bytes of palette data). |
| `core` | via catalog | 20 maps from seven bases (5,567 bytes). Includes `viridis`, `magma`, `inferno`, `plasma`, `cividis`, `turbo`, `gray`, `binary`, `gist_gray`, `gist_yarg` and their reversals. |
| `colorbrewer` | via catalog | 70 ColorBrewer maps, including `rdylgn`. |
| `matplotlib` | via catalog | All 166 Matplotlib maps, including `core` and `colorbrewer`. |
| `cmocean` | via catalog | 42 oceanographic maps. |
| `scientific` | via catalog | Combines `core` and `cmocean`. |
| `rio` | via catalog | `cfastie`, `rplumbo` and `schwarzwald`. |
| `json` | no | Adds `CustomColormap::from_json` / `from_json_value` via `serde_json`. Inputs are capped at 1 MiB and 4096 entries. |

To select only the small set, disable defaults. Cargo combines features across dependencies.

```toml
cmaps = { git = "https://github.com/moradology/cmaps", default-features = false, features = ["core"] }
```

Any palette feature enables `ColormapName`. Its variants and sorted `CATALOG` contain
only the selected ramps, and `ALL` also starts with the generated identity `Grayscale`.
Parsing an omitted name returns `UnknownName`. The aliases `grey` and `ndvi` follow
`gray` and `rdylgn`. Use canonical names for storage because integer discriminants
depend on the enabled set. Default builds preserve the original order and values.

- With no palette features the crate omits `ColormapName` and the embedded tables.
  Custom colormaps, formulas, bivariate presets and OKLab remain available.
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
in [LICENSES/](LICENSES/). Disabling all palette features excludes third-party palette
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

`scripts/check_palette_sources.py` requires outbound network access to fetch
upstream palette definitions. It has no offline fallback.

Release steps are in [RELEASING.md](RELEASING.md).
