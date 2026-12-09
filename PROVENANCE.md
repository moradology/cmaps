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

Family attribution below is by upstream convention and was **not** re-verified against each
upstream's data files; treat it as an audit checklist, not a legal conclusion.

| Family | Names (base, without `_r`) | Upstream license (per cogzilla `NOTICE` / upstream repos) |
|--------|----------------------------|-----------------------------------------------------------|
| **matplotlib** sequential / perceptual | `viridis` `magma` `plasma` `inferno` `cividis` `turbo` `twilight` `twilight_shifted` | Matplotlib license (PSF-based). Note: viridis family is CC0 upstream (mpl-colormaps); `turbo` originates from Google (Apache-2.0) — confirm notice requirements. |
| **matplotlib** classic / misc | `afmhot` `autumn` `binary` `bone` `brg` `bwr` `cmrmap` `cool` `coolwarm` `copper` `cubehelix` `flag` `gist_earth` `gist_gray` `gist_heat` `gist_ncar` `gist_rainbow` `gist_stern` `gist_yarg` `gnuplot` `gnuplot2` `gray` `hot` `hsv` `jet` `nipy_spectral` `ocean` `pink` `prism` `rainbow` `seismic` `spring` `summer` `terrain` `winter` `wistia` | Matplotlib license. `cubehelix` (D. A. Green) and `cmrmap` (C. Rappaport) are third-party algorithms/tables redistributed by matplotlib — check. |
| **matplotlib** qualitative | `accent` `dark2` `paired` `pastel1` `pastel2` `set1` `set2` `set3` `tab10` `tab20` `tab20b` `tab20c` | Matplotlib license; `accent`…`set3` are ColorBrewer (see next row). |
| **ColorBrewer** (via matplotlib) | `blues` `brbg` `bugn` `bupu` `gnbu` `greens` `greys` `oranges` `orrd` `piyg` `prgn` `pubu` `pubugn` `puor` `purd` `purples` `rdbu` `rdgy` `rdpu` `rdylbu` `rdylgn` `reds` `spectral` `ylgn` `ylgnbu` `ylorbr` `ylorrd` (+ qualitative `accent` `dark2` `paired` `pastel1/2` `set1/2/3`) | Apache-2.0, Copyright (c) 2002 Cynthia Brewer, Mark Harrower, The Pennsylvania State University. Requires retaining the ColorBrewer attribution/notice. |
| **cmocean** | `algae` `amp` `balance` `curl` `deep` `delta` `dense` `diff` `haline` `ice` `matter` `oxy` `phase` `rain` `solar` `speed` `tarn` `tempo` `thermal` `topo` `turbid` | MIT, Copyright (c) 2015 Kristen Thyng. |
| **rio-tiler custom** | `cfastie` `rplumbo` `schwarzwald` | BSD-3-Clause (rio-tiler). `cfastie` / `rplumbo` / `schwarzwald` are community-contributed NDVI-style ramps; their individual upstream origins should be confirmed. |

### Families checked and **not** present

* **colorcet** (CC-BY 4.0), **cmasher** (BSD-3-Clause), and **GDAL**-native colour tables are
  *not* included in this crate's data. (Any "rio-tiler/GDAL" ramps are only those inherited via
  rio-tiler above.) If any of these are added later, update this file.

## Code-level (non-data) items

* `Grayscale` — generated identity ramp, no third-party data.
* Aliases `grey`, `grayscale`, `ndvi` → existing catalog entries; no extra data.
* `rio-color` formula semantics (`Gamma`, `Sigmoidal`, `Saturation`) are reimplemented from the
  published `color-operations` 0.4.0 behaviour (rio-tiler 9.4.14); test vectors in
  `tests/data/color_formula_rio.txt` were generated from that implementation (MIT,
  Vincent Sarago / Mapbox; full text: `LICENSES/MIT-color-operations.txt`).
* `oklab` module implements Björn Ottosson's OKLab transform (public domain / MIT, per the
  author's reference implementation).

## Pre-release checklist

- [ ] Confirm per-family licenses above against upstream sources at the pinned versions.
- [x] Ship full upstream texts in `LICENSES/`: rio-tiler BSD-3-Clause, Apache-2.0 (ColorBrewer,
      Turbo), MIT (cmocean, color-operations), with attribution in `NOTICE`.
- [ ] Matplotlib license (PSF-based) is referenced by URL in `NOTICE` but its text is not shipped.
- [x] Crate `license` is the compound `MIT AND BSD-3-Clause AND Apache-2.0`.
