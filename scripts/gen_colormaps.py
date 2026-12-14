#!/usr/bin/env python3
# /// script
# requires-python = ">=3.10"
# dependencies = ["rio-tiler==9.4.14"]
# ///
"""
Generate (or verify) the embedded colormap table `src/colormaps_all.bin`.

Extracts all 211 RGBA8 colormaps (256 entries each) from `rio-tiler`
(`rio_tiler.colormap.cmap`), sorted by lowercase name to match
the `catalog!` name list in `src/name.rs`, and writes them in the
crate's planar byte-delta layout: per colormap, four 256-byte planes (R, G, B, A),
each storing wrapping deltas between consecutive entries (the first entry is a
delta from 0).

Provenance & Licensing:
  Source package: rio-tiler 9.4.14 (BSD-3-Clause), pinned above and enforced below.
  Upstream sources bundled by rio-tiler keep their own terms: Matplotlib
  (PSF-2.0, with Apache-2.0, BSD-3-Clause, MIT and Yorick notices for bundled
  palettes), cmocean (MIT), ColorBrewer (Apache-2.0), `rplumbo` (BSD-3-Clause)
  and `cfastie` / `schwarzwald` (CC-BY-SA-3.0). See `NOTICE` and `PROVENANCE.md`.

Usage (from the crate root; `uv` installs the pinned rio-tiler from the header):
  uv run scripts/gen_colormaps.py --verify   # check the committed table, write nothing
  uv run scripts/gen_colormaps.py            # regenerate src/colormaps_all.bin
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT_BIN = ROOT / "src/colormaps_all.bin"
NAMES_RS = ROOT / "src/name.rs"
SOURCE_RIO_TILER_VERSION = "9.4.14"
ENTRIES = 256


def parse_catalog_names(names_rs: Path) -> list[str]:
    """The names in the `catalog! { Variant => "name", ... }` invocation, in order."""
    text = names_rs.read_text(encoding="utf-8")
    m = re.search(r"^catalog! \{\n(.*?)^\}", text, re.DOTALL | re.MULTILINE)
    if not m:
        raise RuntimeError(f"Could not find the catalog! name list in {names_rs}")
    return re.findall(r'^\s*\w+ => "([^"]+)",$', m.group(1), re.MULTILINE)


def encode_planar_delta(table: list[tuple[int, int, int, int]]) -> bytes:
    """Encode one 256-entry RGBA table as four planes of wrapping byte deltas."""
    out = bytearray(ENTRIES * 4)
    for channel in range(4):
        prev = 0
        for entry in range(ENTRIES):
            value = table[entry][channel]
            out[channel * ENTRIES + entry] = (value - prev) & 0xFF
            prev = value
    return bytes(out)


def build_blob() -> tuple[bytes, list[str], str]:
    import rio_tiler
    from rio_tiler.colormap import cmap

    version = getattr(rio_tiler, "__version__", "unknown")
    names = sorted(cmap.list())
    blob = bytearray()
    for name in names:
        table = cmap.get(name)
        blob += encode_planar_delta(
            [tuple(int(c) for c in table[entry][:4]) for entry in range(ENTRIES)]
        )
    return bytes(blob), names, version


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Generate or verify src/colormaps_all.bin from rio-tiler."
    )
    parser.add_argument(
        "--verify",
        action="store_true",
        help="Verify that the existing colormaps_all.bin matches rio-tiler byte-for-byte without writing.",
    )
    args = parser.parse_args()

    blob, names, version = build_blob()
    if version != SOURCE_RIO_TILER_VERSION:
        raise SystemExit(
            f"installed rio-tiler is {version}, expected {SOURCE_RIO_TILER_VERSION} "
            "(run with `uv run scripts/gen_colormaps.py`)"
        )

    catalog_names = parse_catalog_names(NAMES_RS)
    if names != catalog_names:
        raise SystemExit(
            f"Colormap name list mismatch: rio-tiler has {len(names)} entries, "
            f"src/name.rs has {len(catalog_names)} entries."
        )

    if args.verify:
        existing = OUT_BIN.read_bytes()
        if existing != blob:
            raise SystemExit(
                f"MISMATCH: {OUT_BIN} ({len(existing)} bytes) differs from rio-tiler {version} ({len(blob)} bytes)"
            )
        print(f"OK: {OUT_BIN} matches rio-tiler {version} ({len(names)} colormaps, {len(blob)} bytes)")
        return 0

    OUT_BIN.write_bytes(blob)
    print(f"Wrote {OUT_BIN} from rio-tiler {version} ({len(names)} colormaps, {len(blob)} bytes)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
