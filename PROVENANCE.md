# Provenance of embedded palette data

The Rust code in this crate is MIT-licensed (see `LICENSE`). The palette data is not.
`src/colormap_catalog/*.bin` encodes 211 colormaps × 256 opaque RGBA entries in
104 unique planar RGB delta tables plus sparse corrections. Exactly 52 of the
104 reversed ramps differ from a literal reversal. The decoder restores their
original samples and supplies the constant alpha of 255. The data comes from
the `rio-tiler` colormap collection. That collection
combines third-party palettes released under several licenses. This document lists
every palette in the catalog and every bivariate preset, with its source and license.

## License summary

The `license` field in `Cargo.toml` covers everything in the published package:

```text
MIT AND BSD-3-Clause AND Apache-2.0 AND PSF-2.0 AND CC-BY-SA-3.0 AND LicenseRef-Yorick
```

| SPDX term | Applies to | Full text |
|-----------|------------|-----------|
| `MIT` | Rust code in this crate; cmocean palettes; Wistia palette; `color-operations` / `rio-color` test vectors | `LICENSE`, `LICENSES/MIT-cmocean.txt`, `LICENSES/MIT-Wistia.txt`, `LICENSES/MIT-color-operations.txt` |
| `BSD-3-Clause` | `rio-tiler` export (including `rplumbo`); Vega and D3 category colors (`tab*`) | `LICENSES/BSD-3-Clause-rio-tiler.txt`, `LICENSES/BSD-3-Clause-Vega.txt`, `LICENSES/BSD-3-Clause-D3.txt` |
| `Apache-2.0` | ColorBrewer palettes; Google Turbo | `LICENSES/Apache-2.0.txt`, `LICENSES/ColorBrewer.txt` |
| `PSF-2.0` | Matplotlib colormap definitions. The Matplotlib license is the PSF License Agreement with the Matplotlib Development Team as licensor. | `LICENSES/Matplotlib.txt` |
| `CC-BY-SA-3.0` | `cfastie` and `schwarzwald` | `LICENSES/CC-BY-SA-3.0.txt` |
| `LicenseRef-Yorick` | The seven `gist_*` palettes. The Yorick/GIST notice has no SPDX identifier. | `LICENSES/Yorick.txt` |

The terms are joined with `AND` because the source package contains all of them at
once. Which ones a build carries depends on the selected palette features:

- With `catalog` (the default), the binary embeds the whole 211-map table, including
  the two CC-BY-SA-3.0 entries. A binary distribution must retain the attributions in
  `NOTICE` and the license texts (or, for CC-BY-SA-3.0, its URI).
- With defaults disabled, features select the families listed in the README.
  Only `rio` includes the two CC-BY-SA-3.0 entries.
- With no palette features, no catalog palette data is compiled in. The
  remaining compiled code is MIT-licensed, including the bivariate presets described [below](#bivariate-presets).

crates.io accepts this expression. It was checked with the `spdx` crate (0.13.8)
using the parse mode in crates.io's `src/licenses.rs`, which accepts
`LicenseRef-` terms and rejects unknown bare identifiers.

## Direct source

| Item | Detail |
|------|--------|
| Export source | `rio_tiler.colormap.cmap` from `rio-tiler` **9.4.14** (all 211 entries, resampled to 256 RGBA) |
| Upstream | <https://github.com/cogeotiff/rio-tiler> |
| License | BSD-3-Clause, Copyright (c) 2021 cogeotiff (full text: `LICENSES/BSD-3-Clause-rio-tiler.txt`) |
| Integrity | FNV-1a/64 of all RGBA words, checked by `embedded_catalog_matches_reference_hash` (`0x0298f5c1a48cd5ce`) |

`scripts/gen_colormaps.py` regenerates the table from the pinned `rio-tiler` release, and
`--verify` checks it byte for byte: `uv run scripts/gen_colormaps.py --verify`. The
script's inline metadata pins `rio-tiler==9.4.14`, and it refuses to run against any
other version.

rio-tiler's BSD-3-Clause license covers the export. It cannot relicense palettes that
rio-tiler took from other projects, so each palette below keeps its upstream terms.

## Palette families (107 base names, 211 entries)

The embedded bytes match 166 Matplotlib tables, 42 cmocean tables and three historical
rio-tiler tables. All Matplotlib and cmocean maps have a reversed `_r` twin. The three
rio-tiler tables do not. Reproduce the comparison with
`uv run --python 3.12 scripts/check_palette_sources.py`. It uses
[rio-tiler's sampling recipe](https://github.com/cogeotiff/rio-tiler/blob/9.4.14/rio_tiler/cmap_data/__init__.py)
with Matplotlib 3.10.8 and cmocean 4.0.3. These are matching reference versions; the
export recipe does not record the original versions.

| Family | Names (base, without `_r`) | Count | License |
|--------|----------------------------|------:|---------|
| Matplotlib perceptual | `viridis` `magma` `plasma` `inferno` `cividis` `turbo` `twilight` `twilight_shifted` | 8 | Matplotlib (`PSF-2.0`); Turbo also `Apache-2.0` |
| Matplotlib classic / misc | `afmhot` `autumn` `binary` `bone` `brg` `bwr` `cmrmap` `cool` `coolwarm` `copper` `cubehelix` `flag` `gist_earth` `gist_gray` `gist_heat` `gist_ncar` `gist_rainbow` `gist_stern` `gist_yarg` `gnuplot` `gnuplot2` `gray` `hot` `hsv` `jet` `nipy_spectral` `ocean` `pink` `prism` `rainbow` `seismic` `spring` `summer` `terrain` `winter` `wistia` | 36 | Matplotlib (`PSF-2.0`); `gist_*` also Yorick; `wistia` also `MIT` |
| Matplotlib qualitative | `accent` `dark2` `paired` `pastel1` `pastel2` `set1` `set2` `set3` `tab10` `tab20` `tab20b` `tab20c` | 12 | ColorBrewer (`Apache-2.0`) for the first eight; Vega/D3 (`BSD-3-Clause`) for `tab*` |
| ColorBrewer sequential / diverging (via Matplotlib) | `blues` `brbg` `bugn` `bupu` `gnbu` `greens` `greys` `oranges` `orrd` `piyg` `prgn` `pubu` `pubugn` `puor` `purd` `purples` `rdbu` `rdgy` `rdpu` `rdylbu` `rdylgn` `reds` `spectral` `ylgn` `ylgnbu` `ylorbr` `ylorrd` | 27 | `Apache-2.0`, Copyright (c) 2002 Cynthia Brewer, Mark Harrower and The Pennsylvania State University |
| cmocean | `algae` `amp` `balance` `curl` `deep` `delta` `dense` `diff` `haline` `ice` `matter` `oxy` `phase` `rain` `solar` `speed` `tarn` `tempo` `thermal` `topo` `turbid` | 21 | `MIT`, Copyright (c) 2015 Kristen M. Thyng |
| rio-tiler historical tables | `cfastie` `rplumbo` `schwarzwald` | 3 | `cfastie`, `schwarzwald`: `CC-BY-SA-3.0`; `rplumbo`: `BSD-3-Clause` |

8 + 36 + 12 + 27 + 21 + 3 = 107 base names. (8 + 36 + 12 + 27 + 21) × 2 + 3 = 211 entries.

### Third-party palettes inside Matplotlib

Matplotlib 3.10.8 ships two palette-specific license files, `LICENSE_COLORBREWER` and
`LICENSE_YORICK`. Both are reproduced in `LICENSES/`. Its other bundled license files
cover fonts, a Qt editor, a car logo, Solarized styles and JavaScript, none of which
this crate uses. The credits in
[`_cm.py`](https://github.com/matplotlib/matplotlib/blob/v3.10.8/lib/matplotlib/_cm.py)
and [`_cm_listed.py`](https://github.com/matplotlib/matplotlib/blob/v3.10.8/lib/matplotlib/_cm_listed.py)
are:

| Palette(s) | Credit | Terms in this crate |
|------------|--------|---------------------|
| ColorBrewer (35 bases, including the eight qualitative maps) | Cynthia Brewer, Mark Harrower, The Pennsylvania State University | `Apache-2.0`; `LICENSES/ColorBrewer.txt` and `LICENSES/Apache-2.0.txt` |
| `gist_earth` `gist_gray` `gist_heat` `gist_ncar` `gist_rainbow` `gist_stern` `gist_yarg` | David H. Munro, Yorick/GIST; Copyright (c) 1996 The Regents of the University of California | `LicenseRef-Yorick`; `LICENSES/Yorick.txt` |
| `wistia` | Wistia heatmap palette, Copyright (c) 2014 jringenberg | `MIT`; `LICENSES/MIT-Wistia.txt` |
| `tab10` `tab20` `tab20b` `tab20c` | Vega category scales, which use the D3 colors | `BSD-3-Clause`; see [below](#categorical-palettes-from-vega-and-d3) |
| `turbo` | Google LLC, 2019 (Anton Mikhailov) | `Apache-2.0`; `LICENSES/Apache-2.0.txt` |
| `viridis` `magma` `plasma` `inferno` | Nathaniel J. Smith, Stéfan van der Walt, Eric Firing | Dedicated to the public domain under CC0 by the authors ([BIDS/colormap](https://github.com/BIDS/colormap/blob/master/LICENSE.txt)). Distributed here under the Matplotlib license. |
| `cubehelix` | D. A. Green, "A colour scheme for the display of astronomical intensity images" (2011) | A published formula, computed by Matplotlib's code. Matplotlib license. |
| `cmrmap` | Carey Rappaport, "A Color Map for Effective Black-and-White Rendering of Color-Scale Images" | Control points as distributed by Matplotlib. Matplotlib license. |
| `coolwarm` | Kenneth Moreland, "Diverging Color Maps for Scientific Visualization" (`CoolWarmFloat33.csv`) | As distributed by Matplotlib. Matplotlib license. |
| `cividis`, `twilight`, `twilight_shifted`, and the remaining classic maps (`jet`, `hot`, `gnuplot`, `terrain`, …) | Matplotlib Development Team and contributors | Matplotlib license |

Matplotlib distributes no separate license text for cubehelix, CMRmap or coolwarm. The
crate credits them in `NOTICE` and relies on the Matplotlib license, which covers
Matplotlib's distribution of these definitions.

### Categorical palettes from Vega and D3

[Vega 2.6.5](https://github.com/vega/vega/blob/v2.6.5/src/core/config.js#L101-L104)
uses D3 for its four category scales. The [D3 3.5.17 color lists](https://github.com/d3/d3/blob/v3.5.17/src/scale/category.js)
reproduce all eight `tab10`, `tab20`, `tab20b`, `tab20c` and reversed tables when
sampled as Matplotlib listed colormaps. `scripts/check_palette_sources.py` checks this.
Both BSD notices are in `LICENSES/`.

### rio-tiler historical tables

All three match the [historical rio-tiler text tables](https://github.com/cogeotiff/rio-tiler/tree/59514ff8b1f15d4941ea2c8bcd31b44a153d774c/rio_tiler/cmap)
after dropping the initial black row and adding opaque alpha. The verifier downloads
these three files from that commit.

- **`cfastie` — CC-BY-SA-3.0.** Chris Fastie published the palette as the `NDVI_VGYRM.lut`
  attachment to [New NDVI colormap](https://github.com/publiclab/publiclab-archive/blob/f522bd0704755aef6259bfc9d301cf03aff2d3b0/notes/cfastie/08-26-2014/new-ndvi-colormap.md)
  (Public Lab, August 26, 2014). [Attachment 7012](https://github.com/publiclab/publiclab-archive/blob/f522bd0704755aef6259bfc9d301cf03aff2d3b0/i/7012.md)
  records the upload on September 24, 2014. On that day
  [Public Lab's site template](https://github.com/publiclab/plots2/blob/20cec2c0e1eac2ec718730b6d3a1c415e5407963/app/views/layouts/application.html.erb#L306-L310)
  placed contributions under CC BY-SA 3.0 Unported unless marked otherwise. The note
  marks no exception. The note also says the LUT was shared with the Fiji
  PhotoMonitoringPlugin. That plugin's [same-name LUT](https://github.com/nedhorning/PhotoMonitoringPlugin/blob/32dd9826e5c639087857c68f5f1e8fd036d7c802/downloads/luts/NDVI_VGYRM.lut)
  matches all 256 RGB entries after raising 98 zero channel values to one, and the
  verifier checks this. The [plugin's GPL statement](https://github.com/nedhorning/PhotoMonitoringPlugin/blob/32dd9826e5c639087857c68f5f1e8fd036d7c802/README.md)
  covers the plugin software. This crate does not depend on that statement: it relies
  on the author's own CC BY-SA 3.0 publication on Public Lab.
- **`rplumbo` — BSD-3-Clause.** Contributed directly to rio-tiler by DanSchoppe in
  [PR 90](https://github.com/cogeotiff/rio-tiler/pull/90). It has no earlier upstream,
  so it carries rio-tiler's license.
- **`schwarzwald` — CC-BY-SA-3.0.** From cpt-city's `wiki-schwarzwald-cont`. The
  [palette directory's attribution record](https://github.com/qgis/QGIS/blob/12b5a43ac32e71cb4f34a543da7097d489d87f4d/resources/cpt-city-qgis-min/wkp/schwarzwald/COPYING.xml)
  credits W-j-s and Jide (2012) and cites CC BY-SA 3.0 Unported. Its source is the
  legend of [the Wikimedia Commons terrain map](https://commons.wikimedia.org/wiki/File:Schwarzwald-topographie.png).

#### Why the share-alike tables are kept

`cfastie` and `schwarzwald` are part of the 211-name rio-tiler/TiTiler set that the
catalog reproduces exactly. `ColormapName::CATALOG` (and its name parsing), the
`embedded_catalog_matches_reference_hash` integrity test, the `apply_cmap_oracle`
fixtures (`tests/data/apply_cmap_oracle.txt`) and `scripts/gen_colormaps.py --verify`
all depend on them. Removing them would break that parity for downstream tile servers.

Keeping them is compatible with the crate's MIT code. Under CC BY-SA 3.0 §1, a
Collection in which the work appears unmodified is not an Adaptation. The share-alike
clause (§4(b)) therefore applies only to the two tables and to changes made to them,
not to the surrounding code or to the other palettes. Distributors must keep the
attribution in `NOTICE`, include the license or its URI, and not add restrictions to
these two tables (§4(a), §4(c)). The crate treats the conversion to 256 opaque RGBA8
entries as a possible Adaptation, so the converted tables are offered under
CC-BY-SA-3.0. Users who need a catalog without share-alike terms can disable the
default `catalog` feature and select `matplotlib` and `cmocean` without `rio`.

## Bivariate presets

[`src/bivariate.rs`](src/bivariate.rs) builds each preset from four corner colors,
`[x0y0, x1y0, x0y1, x1y1]`, interpolated bilinearly in OKLab into a 256 × 256 table at
runtime. No palette table is embedded. The only inputs are the 12 hex values below,
and they are compiled regardless of the `catalog` feature.

| Preset | Corners | Source |
|--------|---------|--------|
| `joshua_stevens` | `#e8e8e8` `#c85a5a` `#64acbe` `#574249` | Corner colors of a sequential scheme from Joshua Stevens, [Bivariate Choropleth Maps: A How-to Guide](https://www.joshuastevens.net/cartography/make-a-bivariate-choropleth-map/). The guide offers its example schemes as ones "you're free to use". |
| `teal_magenta` | `#f3f3f3` `#be64ac` `#5ac8c8` `#3b4994` | Corner colors of the pink/cyan scheme in the same guide, under the same terms. |
| `blue_orange` | `#e8e8e8` `#e4a03c` `#4f8fc0` `#3c3c46` | Original to this project. Written for cogzilla's bivariate rendering (cogzilla commit `ac2136773`) as a light-grey origin, gold and blue axes and a dark neutral corner. MIT. |
| `purple_green` | `#f3f3f3` `#8c62aa` `#4daf4a` `#2a3a3a` | Original to this project, from the same commit, with a purple/green complementary pair. The green corner equals ColorBrewer Set1's `#4daf4a`, credited under the ColorBrewer notice. MIT. |

The crate reproduces no table, image or other expression from these sources. It
reproduces only the endpoint colors and credits Joshua Stevens in `NOTICE` and in the
`Colormap2dName` docs.

## Code-level (non-data) items

- `Grayscale` — a generated identity ramp with no third-party data.
- Aliases `grey` and `ndvi` point to existing catalog entries (`gray`, `rdylgn`) and
  add no data.
- `rio-color` formula semantics (`Gamma`, `Sigmoidal`, `Saturation`) are reimplemented
  from the published behavior of `color-operations` 0.4.0 (rio-tiler 9.4.14). The test
  vectors in `tests/data/color_formula_rio.txt` were generated from that
  implementation (MIT; Vincent Sarago and Mapbox; `LICENSES/MIT-color-operations.txt`).
  `tests/data/` is not part of the published package.
- The `oklab` module implements Björn Ottosson's published OKLab transform (the
  reference code is public domain or MIT, at the user's option).

## Audit record (cmaps#8)

The pre-release provenance audit ([#8](https://github.com/moradology/cmaps/issues/8))
is complete:

- **Coverage.** All 107 base names (211 entries) belong to exactly one family above, and
  each family has a named source and license. All four bivariate presets are accounted
  for. `scripts/check_palette_sources.py` re-derives every table from pinned upstream
  sources.
- **License texts.** Every term in the expression has a full text in `LICENSES/`. No
  texts were missing: Matplotlib's palette-specific files (ColorBrewer, Yorick), the
  Wistia, Vega, D3, cmocean, rio-tiler, color-operations/rio-color and CC BY-SA 3.0
  texts were all present. Turbo and ColorBrewer share `Apache-2.0.txt`.
- **Share-alike tables.** `cfastie` and `schwarzwald` are kept and licensed
  CC-BY-SA-3.0 (rationale above). The term appears in `Cargo.toml`, `NOTICE` and
  `README.md`.
- **Bivariate presets.** Two are attributed to Joshua Stevens, whose guide offers the
  schemes for use. Two are original to this project. Only corner colors are used.
- **Package metadata.** `Cargo.toml` uses the expression in
  [License summary](#license-summary), which parses under crates.io's rules.
  `cargo package` ships `LICENSE`, `LICENSES/`, `NOTICE` and this file.

Re-run the audit when the pinned `rio-tiler` version changes, a palette is added or a
bivariate preset is added.
