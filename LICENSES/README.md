# Third-party license texts

Full upstream license texts for the third-party data and test vectors in this crate.
See `../NOTICE` for attributions and `../PROVENANCE.md` for the per-palette breakdown.
The crate's own code is MIT (`../LICENSE`).

`Cargo.toml` declares
`MIT AND BSD-3-Clause AND Apache-2.0 AND PSF-2.0 AND CC-BY-SA-3.0 AND LicenseRef-Yorick`.
Each SPDX term maps to the files below.

| File | SPDX term | Covers |
|------|-----------|--------|
| `BSD-3-Clause-rio-tiler.txt` | `BSD-3-Clause` | `rio-tiler` colormap export (`src/colormap_catalog/*.bin`) and `rplumbo`; verbatim from <https://github.com/cogeotiff/rio-tiler/blob/9.4.14/LICENSE> |
| `BSD-3-Clause-Vega.txt` | `BSD-3-Clause` | [Vega v2.6.5](https://github.com/vega/vega/blob/v2.6.5/LICENSE) category scales used by Matplotlib's `tab*` maps |
| `BSD-3-Clause-D3.txt` | `BSD-3-Clause` | [D3 v3.5.17](https://github.com/d3/d3/blob/v3.5.17/LICENSE) color tables for those scales |
| `Apache-2.0.txt` | `Apache-2.0` | ColorBrewer and Google Turbo palettes (via Matplotlib / rio-tiler); SPDX `Apache-2.0` text |
| `ColorBrewer.txt` | `Apache-2.0` | [ColorBrewer notice distributed by Matplotlib](https://github.com/matplotlib/matplotlib/blob/v3.10.8/LICENSE/LICENSE_COLORBREWER) |
| `Matplotlib.txt` | `PSF-2.0` | [Matplotlib v3.10.8 license](https://github.com/matplotlib/matplotlib/blob/v3.10.8/LICENSE/LICENSE), the PSF License Agreement with the Matplotlib Development Team as licensor; covers all 83 Matplotlib base maps |
| `Yorick.txt` | `LicenseRef-Yorick` | [GIST/Yorick notice distributed by Matplotlib](https://github.com/matplotlib/matplotlib/blob/v3.10.8/LICENSE/LICENSE_YORICK) for the seven `gist_*` maps. The notice has no SPDX identifier. |
| `MIT-Wistia.txt` | `MIT` | [Wistia heatmap](https://github.com/wistia/heatmap-palette/blob/5647641101bbe6e6b3ac409782e5a99ee3e5f65d/LICENSE) (`wistia`) |
| `MIT-cmocean.txt` | `MIT` | cmocean palettes; verbatim from <https://github.com/matplotlib/cmocean/blob/v4.0.3/LICENSE.txt> |
| `MIT-color-operations.txt` | `MIT` | `tests/data/color_formula_rio.txt` vectors (color-operations and rio-color notices); from <https://github.com/vincentsarago/color-operations/blob/main/LICENSE> |
| `CC-BY-SA-3.0.txt` | `CC-BY-SA-3.0` | [CC BY-SA 3.0 Unported](https://creativecommons.org/licenses/by-sa/3.0/legalcode.txt) for `cfastie` (Public Lab) and `schwarzwald` (cpt-city) |

The `viridis`, `magma`, `plasma` and `inferno` authors dedicated those maps to the
public domain under CC0. CC0 imposes no conditions, so the crate ships no CC0 text and
distributes those maps under the Matplotlib license. A build with the `catalog` feature
disabled compiles none of the palette data listed here.
