# cmaps

211 built-in colormaps, zero-allocation 256-entry lookup tables, and
[`rio-color`](https://github.com/mapbox/rio-color)-style color formulas — in pure, safe Rust
(`#![forbid(unsafe_code)]`) with a single small dependency (`serde_json`, for custom JSON colormaps).

* **Catalog** — 211 named maps (matplotlib, cmocean, ColorBrewer, rio-tiler extras; each with an
  `_r` reversed twin where applicable), resolved to a static `ColormapLut`.
* **Zero-alloc LUT** — each map is a 64-byte-aligned `[u32; 256]` RGBA + `[[u8; 3]; 256]` RGB table,
  decoded once on first use; lookups never allocate.
* **Custom colormaps** — TiTiler-style JSON: discrete classes, linear ramps (sRGB or OKLab), intervals.
* **Color formulas** — `Gamma`, `Sigmoidal`, `Saturation` (rio-color compatible, LCH saturation),
  fused into three 256-byte LUTs.

## Quickstart

```rust
use cmaps::{ColorFormula, ColormapName};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Look up a colormap and a color for byte value 200.
    let lut = "viridis".parse::<ColormapName>()?.lut();
    let [r, g, b] = lut.rgb[200];
    println!("viridis[200] = #{r:02x}{g:02x}{b:02x}");

    // Apply a rio-color formula to that pixel.
    let formula = ColorFormula::parse("Gamma RGB 1.5 Sigmoidal RGB 10 0.35 Saturation 1.2")?;
    let (r, g, b) = formula.apply_rgb(r, g, b);
    println!("graded      = #{r:02x}{g:02x}{b:02x}");
    Ok(())
}
```

## API overview

| Item | Purpose |
|------|---------|
| `ColormapName`, `COLORMAP_CATALOG_NAMES` | Parse/list the 211 names (+ aliases `grey`, `grayscale`, `ndvi`) |
| `ColormapLut` | 256-entry RGBA/RGB table; `nodata_plte()` for indexed-PNG palettes |
| `CustomColormap`, `ColormapSpace` | JSON colormaps with sRGB/OKLab interpolation |
| `ColorFormula` | `parse`, `apply_rgb`, `apply_buffer_in_place` |
| `oklab` | OKLab ↔ sRGB helpers |
| `ParseColormapError`, `ColorFormulaError` | Error types |

## WASM

No threads, I/O, or platform APIs: `cargo check --target wasm32-unknown-unknown` is part of CI.
The catalog adds ~211 KiB of static data to the binary.

## License

Code: MIT. Palette data derives from several upstream projects — see
[`PROVENANCE.md`](PROVENANCE.md) before redistributing.
