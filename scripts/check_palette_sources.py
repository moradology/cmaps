#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11,<3.14"
# dependencies = ["matplotlib==3.10.8", "cmocean==4.0.3", "numpy==2.3.5"]
# ///
"""Check the embedded tables against pinned sources. Run with uv from the repo.

The three custom tables come from the last rio-tiler commit before its switch
to NumPy binaries. See PROVENANCE.md for credits and unresolved rights.
"""

import io
from collections import Counter
from urllib.request import urlopen

import cmocean
import matplotlib
import numpy as np

from gen_colormaps import NAMES_RS, OUT_BIN, encode_planar_delta, parse_catalog_names

BASE = "https://raw.githubusercontent.com/cogeotiff/rio-tiler/59514ff8b1f15d4941ea2c8bcd31b44a153d774c/rio_tiler/cmap"
CUSTOM = {"cfastie", "rplumbo", "schwarzwald"}


def custom_table(name):
    with urlopen(f"{BASE}/{name}.txt", timeout=30) as response:
        rgb = np.loadtxt(io.BytesIO(response.read()), dtype=int)
    if rgb.shape != (257, 3):
        raise ValueError(f"Unexpected shape for {name}: {rgb.shape}")
    # rio-tiler dropped the leading black row and made all entries opaque.
    return np.column_stack((rgb[1:], np.full(256, 255)))


def main():
    sources = {
        "Matplotlib": {n.lower(): matplotlib.colormaps[n] for n in matplotlib.colormaps},
        "cmocean": {n.lower(): c for n, c in cmocean.cm.cmap_d.items()},
    }
    counts = Counter()
    samples = np.linspace(0, 1, 256)
    blob = OUT_BIN.read_bytes()
    names = parse_catalog_names(NAMES_RS)
    if len(blob) != 1024 * len(names):
        raise SystemExit("Unexpected embedded table length")
    for index, name in enumerate(names):
        if name in CUSTOM:
            family = "custom"
            table = custom_table(name)
        else:
            family = next((f for f, maps in sources.items() if name in maps), None)
            if family is None:
                raise SystemExit(f"No source for {name}")
            table = (sources[family][name](samples) * 255).astype("uint8")
        if encode_planar_delta(table.tolist()) != blob[index * 1024 : (index + 1) * 1024]:
            raise SystemExit(f"Source mismatch for {name} ({family})")
        counts[family] += 1
    print(f"Matched {len(names)} tables: {dict(counts)}")


if __name__ == "__main__":
    main()
