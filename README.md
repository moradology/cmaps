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
    let mut rgba = [0xff; 16];
    ColormapName::Viridis.lut().apply_f32(&elevation, Rescale::new(0.0, 3000.0), &mut rgba);
    assert_eq!(rgba[..4], [0; 4]); // NaN -> transparent nodata

    // Grading folded into the LUT: zero per-pixel cost, byte-identical output.
    let formula: ColorFormula = "Gamma RGB 1.5 Sigmoidal RGB 10 0.35".parse()?;
    let lut = ColormapName::Viridis.lut().reversed().graded(&formula);
    assert_eq!(lut.rgba_at(0)[3], 255);

    let ramp = CustomColormap::linear([(0.0, [0, 97, 71, 255]), (3000.0, [255; 4])], ColormapSpace::Oklab)?;
    assert_eq!(ramp.color_at(0.0), [0, 97, 71, 255]); // OKLab-blended ramp
    Ok(())
}
```

`cargo run --example quickstart` runs a similar program.

## Streaming and GPU rendering

With the default `catalog` feature, borrow the palette once before processing a tile.
The first access decodes the requested ramp into static storage without heap allocation.
Both views share those bytes. This cache is independent of `ColormapName::lut()`,
so using both paths can decode a ramp twice.

```rust
use cmaps::ColormapName;

let table: &'static [[u8; 4]; 256] = ColormapName::static_rgba_by_name("viridis").unwrap();
let bytes: &'static [u8; 1024] = ColormapName::Viridis.static_rgba_bytes();
let index = 128_u8;
assert_eq!(table[usize::from(index)], bytes[512..516]);
```

For a fused SIMD pipeline, hoist `name.static_rgba_table()` outside the loop and
index it with each rescaled byte. For WebGL, upload `bytes` as a 256 × 1 RGBA8
texture with nearest filtering to emulate a 1D lookup. The Rust view needs no
staging copy. The graphics API may still copy during upload.

The engine handles rescaling, nodata and pixel output in its kernel or shader.
Skip the CPU `apply_*` methods when the engine already performs those steps.

## Rescaling

By default `Rescale::to_index` rounds to the nearest byte, with ties going up. In byte
coordinates, index 0 covers `[0, 0.5)`, each interior index k covers `[k − 0.5, k + 0.5)`,
and 255 covers `[254.5, 255]`. LUTs and rescaled discrete maps use these indices. Linear
ramps and half-open intervals use the unrounded `Rescale::to_byte` coordinate.

Raster samples widen from `f32` to `f64` without endpoint snapping. For example,
`0.7_f32` on `0.0..=0.7` maps just below 255. It selects index 255 but falls in
`[254, 255)` for interval lookup.

TiTiler does not round. rio-tiler rescales in `f64`, stores the result in the raster's
own array and casts it to `uint8`, which truncates, and its colormap then sees only those
bytes. `Rescale::with_rounding` reproduces that: `Rounding::Truncate` for integer and
`float64` rasters, `Rounding::TruncateF32` for `float32` rasters, whose store first rounds
the value to `f32`. With either, `to_index`, the LUT and discrete lookups, and
`CustomColormap::color_at_rescaled` for every kind of map use the truncated byte. NaN
still renders transparent. Interval maps keep a 1 KiB table of their colours at the 256
bytes, so in these modes a rescaled interval lookup is one index, as for a discrete map.

```rust
use cmaps::{Rescale, Rounding};

let titiler = Rescale::new(0.0, 1000.0).with_rounding(Rounding::Truncate);
assert_eq!(titiler.to_index(500.0), 127); // 127.5 truncates
assert_eq!(Rescale::new(0.0, 1000.0).to_index(500.0), 128);

let float32 = Rescale::new(0.0, 0.7).with_rounding(Rounding::TruncateF32);
assert_eq!(float32.to_index(f64::from(0.7_f32)), 255);
```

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
