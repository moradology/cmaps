# Provenance of embedded palette data

The code in this crate is MIT-licensed (see `LICENSE`). The **palette data** in
`src/colormaps_all.bin` (211 colormaps × 256 RGBA entries, planar byte-delta encoded) is *not*
original work: it is a derived export of the `rio-tiler` colormap collection, which in turn
aggregates third-party palettes under several different licenses. **Audit this file before
publishing to crates.io.**

## Direct source

| Item | Detail |
|------|--------|
| Export source | `rio_tiler.colormap.cmap` from `rio-tiler` **9.4.14** (all 211 entries, resampled to 256 RGBA) |
| Upstream | <https://github.com/cogeotiff/rio-tiler> |
| License | BSD-3-Clause, Copyright (c) 2021 cogeotiff (full text: `LICENSES/BSD-3-Clause-rio-tiler.txt`) |
| Integrity | FNV-1a/64 of all RGBA words, checked by `embedded_catalog_matches_reference_hash` (`0x0298f5c1a48cd5ce`) |

`scripts/gen_colormaps.py` regenerates the table from the pinned `rio-tiler` release and
`--verify` checks it byte-for-byte: `uv run scripts/gen_colormaps.py --verify` (the script's
inline metadata pins `rio-tiler==9.4.14`, and it refuses to run against any other version).

## Palette families inside the 211 entries (107 base names, most with an `_r` reversed twin)

The embedded bytes match 166 Matplotlib tables, 42 cmocean tables and three
historical rio-tiler tables, including all reversed entries. Reproduce with
`uv run --python 3.12 scripts/check_palette_sources.py`. This uses [rio-tiler's sampling
recipe](https://github.com/cogeotiff/rio-tiler/blob/9.4.14/rio_tiler/cmap_data/__init__.py)
with Matplotlib 3.10.8 and cmocean 4.0.3. These are matching reference versions.
The export recipe does not specify the original versions. Matching bytes alone
cannot establish redistribution rights.

[Matplotlib's source](https://github.com/matplotlib/matplotlib/blob/v3.10.8/lib/matplotlib/_cm.py)
credits D. A. Green (`cubehelix`), Carey Rappaport (`cmrmap`), Kenneth Moreland
(`coolwarm`), Vega (the `tab` series), Wistia (`wistia`) and David H. Munro
(the seven `gist_` palettes). See [LICENSES](LICENSES/README.md) for the Matplotlib,
Yorick, Wistia and ColorBrewer notices.

| Family | Names (base, without `_r`) | Source and license notes |
|--------|----------------------------|-----------------------------------------------------------|
| **matplotlib** sequential / perceptual | `viridis` `magma` `plasma` `inferno` `cividis` `turbo` `twilight` `twilight_shifted` | Matplotlib distribution. Google Turbo attribution in `NOTICE`. |
| **matplotlib** classic / misc | `afmhot` `autumn` `binary` `bone` `brg` `bwr` `cmrmap` `cool` `coolwarm` `copper` `cubehelix` `flag` `gist_earth` `gist_gray` `gist_heat` `gist_ncar` `gist_rainbow` `gist_stern` `gist_yarg` `gnuplot` `gnuplot2` `gray` `hot` `hsv` `jet` `nipy_spectral` `ocean` `pink` `prism` `rainbow` `seismic` `spring` `summer` `terrain` `winter` `wistia` | Matplotlib distribution. See the additional credits above. |
| **matplotlib** qualitative | `accent` `dark2` `paired` `pastel1` `pastel2` `set1` `set2` `set3` `tab10` `tab20` `tab20b` `tab20c` | ColorBrewer through `set3`. The remaining four maps come via Vega. |
| **ColorBrewer** (via matplotlib) | `blues` `brbg` `bugn` `bupu` `gnbu` `greens` `greys` `oranges` `orrd` `piyg` `prgn` `pubu` `pubugn` `puor` `purd` `purples` `rdbu` `rdgy` `rdpu` `rdylbu` `rdylgn` `reds` `spectral` `ylgn` `ylgnbu` `ylorbr` `ylorrd` (+ qualitative `accent` `dark2` `paired` `pastel1/2` `set1/2/3`) | Apache-2.0, Copyright (c) 2002 Cynthia Brewer, Mark Harrower, The Pennsylvania State University. Requires retaining the ColorBrewer attribution/notice. |
| **cmocean** | `algae` `amp` `balance` `curl` `deep` `delta` `dense` `diff` `haline` `ice` `matter` `oxy` `phase` `rain` `solar` `speed` `tarn` `tempo` `thermal` `topo` `turbid` | MIT, Copyright (c) 2015 Kristen Thyng. |
| **rio-tiler custom** | `cfastie` `rplumbo` `schwarzwald` | See the three source records below. |

### Categorical palettes from Vega and D3

[Vega 2.6.5](https://github.com/vega/vega/blob/v2.6.5/src/core/config.js#L101-L104)
uses D3 for its four category scales. The [D3 3.5.17 color lists](https://github.com/d3/d3/blob/v3.5.17/src/scale/category.js)
reproduce all eight `tab10`, `tab20`, `tab20b`, `tab20c` and reversed tables
when sampled as Matplotlib listed colormaps. These are reference versions.
Both BSD notices are included in [LICENSES](LICENSES/README.md).

### Three additional tables

All three match the [historical rio-tiler text tables](https://github.com/cogeotiff/rio-tiler/tree/59514ff8b1f15d4941ea2c8bcd31b44a153d774c/rio_tiler/cmap)
after dropping the initial black row and adding opaque alpha. The verifier downloads
these three files from that commit.

- `cfastie` credits [New NDVI colormap](https://github.com/publiclab/publiclab-archive/blob/f522bd0704755aef6259bfc9d301cf03aff2d3b0/notes/cfastie/08-26-2014/new-ndvi-colormap.md)
  by cfastie. The note was updated to link `NDVI_VGYRM.lut`. [Attachment 7012](https://github.com/publiclab/publiclab-archive/blob/f522bd0704755aef6259bfc9d301cf03aff2d3b0/i/7012.md)
  records the upload on September 24, 2014. [Public Lab's site template that day](https://github.com/publiclab/plots2/blob/20cec2c0e1eac2ec718730b6d3a1c415e5407963/app/views/layouts/application.html.erb#L306-L310)
  specified CC BY-SA 3.0 Unported by default and allowed marked exceptions.
  The archive record contains a path, without the original file or separate terms.

  The note mentions sharing the LUT with the Fiji plugin. Its [same-name LUT](https://github.com/nedhorning/PhotoMonitoringPlugin/blob/32dd9826e5c639087857c68f5f1e8fd036d7c802/downloads/luts/NDVI_VGYRM.lut)
  matches all 256 RGB entries after raising 98 zero channel values to one.
  The verifier above checks this comparison. The [plugin's GPL statement](https://github.com/nedhorning/PhotoMonitoringPlugin/blob/32dd9826e5c639087857c68f5f1e8fd036d7c802/README.md)
  describes the plugin. This comparison does not establish which terms apply
  to the original attachment.
- `rplumbo` was contributed by [DanSchoppe in rio-tiler PR 90](https://github.com/cogeotiff/rio-tiler/pull/90).
- `schwarzwald` credits cpt-city's `wiki-schwarzwald-cont`. The [palette directory's
  attribution record](https://github.com/qgis/QGIS/blob/12b5a43ac32e71cb4f34a543da7097d489d87f4d/resources/cpt-city-qgis-min/wkp/schwarzwald/COPYING.xml)
  names W-j-s and Jide (2012) and cites CC BY-SA 3.0 Unported. See
  [the terrain map](https://commons.wikimedia.org/wiki/File:Schwarzwald-topographie.png)
  and `LICENSES/CC-BY-SA-3.0.txt`.

## Bivariate palettes

[`src/bivariate.rs`](src/bivariate.rs) generates four tables from corner colors
using bilinear interpolation in OKLab. These presets are compiled independently
of the `catalog` feature. The source credits `joshua_stevens` and `teal_magenta`
to [Joshua Stevens' guide](https://www.joshuastevens.net/cartography/make-a-bivariate-choropleth-map/),
which offers the example schemes for use. The source gives no origin for the
`blue_orange` and `purple_green` corners.

## Code-level (non-data) items

* `Grayscale` — generated identity ramp, no third-party data.
* Aliases `grey`, `ndvi` → existing catalog entries; no extra data.
* `rio-color` formula semantics (`Gamma`, `Sigmoidal`, `Saturation`) are reimplemented from the
  published `color-operations` 0.4.0 behaviour (rio-tiler 9.4.14); test vectors in
  `tests/data/color_formula_rio.txt` were generated from that implementation (MIT,
  Vincent Sarago / Mapbox; full text: `LICENSES/MIT-color-operations.txt`).
* `oklab` module implements Björn Ottosson's OKLab transform (public domain / MIT, per the
  author's reference implementation).

## Remaining release review

Keep [#8](https://github.com/moradology/cmaps/issues/8) open pending these decisions.

- [ ] Confirm the terms for the original `cfastie` LUT and review the share-alike
      sources for `cfastie` and `schwarzwald` before distributing the palette data.
- [ ] Review any additional source-specific conditions for Matplotlib's third-party palettes.
- [ ] Confirm the origin of the two uncredited bivariate presets and the terms
      for distributing the Stevens-derived corner colors.
- [ ] Reconcile `Cargo.toml` with the final catalog and license review. Its current
      expression omits terms identified above.
