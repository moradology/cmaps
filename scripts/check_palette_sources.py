#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11,<3.14"
# dependencies = ["matplotlib==3.10.8", "cmocean==4.0.3", "numpy==2.3.5"]
# ///
"""Check the embedded tables against pinned sources. Run with uv from the repo.

The three custom tables come from the last rio-tiler commit before its switch
to NumPy binaries. See PROVENANCE.md for credits and license terms.
"""

import io
import re
from collections import Counter
from urllib.request import urlopen

import cmocean
import matplotlib
import numpy as np

from gen_colormaps import OUT, ROOT, generate

BASE = "https://raw.githubusercontent.com/cogeotiff/rio-tiler/59514ff8b1f15d4941ea2c8bcd31b44a153d774c/rio_tiler/cmap"
CUSTOM = {"cfastie", "rplumbo", "schwarzwald"}


def custom_table(name):
    with urlopen(f"{BASE}/{name}.txt", timeout=30) as response:
        rgb = np.loadtxt(io.BytesIO(response.read()), dtype=int)
    if rgb.shape != (257, 3):
        raise ValueError(f"Unexpected shape for {name}: {rgb.shape}")
    # rio-tiler dropped the leading black row and made all entries opaque.
    return np.column_stack((rgb[1:], np.full(256, 255)))


def check_additional_references(blob, names):
    # Compare data only. Neither reference is an input to the catalog generator.
    lut_url = (
        "https://raw.githubusercontent.com/nedhorning/PhotoMonitoringPlugin/"
        "32dd9826e5c639087857c68f5f1e8fd036d7c802/downloads/luts/NDVI_VGYRM.lut"
    )
    with urlopen(lut_url, timeout=30) as response:
        rgb = np.frombuffer(response.read(), dtype=np.uint8).reshape(3, 256).T
    if np.count_nonzero(rgb == 0) != 98:
        raise SystemExit("Unexpected zero count in the Fiji NDVI_VGYRM LUT")
    rgba = np.column_stack((np.maximum(rgb, 1), np.full(256, 255)))
    check_table(blob, names.index("cfastie"), rgba, "Fiji NDVI_VGYRM")

    d3_url = "https://raw.githubusercontent.com/d3/d3/v3.5.17/src/scale/category.js"
    with urlopen(d3_url, timeout=30) as response:
        source = response.read().decode()
    for suffix in ("10", "20", "20b", "20c"):
        match = re.search(rf"var d3_category{suffix} = \[(.*?)\]", source, re.S)
        if not match:
            raise SystemExit(f"Missing D3 category{suffix}")
        colors = re.findall(r"0x([0-9a-f]{6})", match[1])
        for reverse in (False, True):
            name = "tab" + suffix + ("_r" if reverse else "")
            values = ["#" + color for color in colors]
            if reverse:
                values.reverse()
            cmap = matplotlib.colors.ListedColormap(values)
            rgba = (cmap(np.linspace(0, 1, 256)) * 255).astype("uint8")
            check_table(blob, names.index(name), rgba, f"D3 {name}")


def check_table(blob, index, table, source):
    if table.astype("uint8").tobytes() != blob[index * 1024 : (index + 1) * 1024]:
        raise SystemExit(f"Source mismatch for {source}")


def main():
    sources = {
        "Matplotlib": {n.lower(): matplotlib.colormaps[n] for n in matplotlib.colormaps},
        "cmocean": {n.lower(): c for n, c in cmocean.cm.cmap_d.items()},
    }
    counts = Counter()
    rgb = {}
    samples = np.linspace(0, 1, 256)
    # The pre-deduplication API recording starts with the synthetic identity ramp.
    data = ROOT / "tests/data"
    blob = (data / "catalog.rgba").read_bytes()[1024:]
    names = (data / "catalog_names.txt").read_text().splitlines()[1:]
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
        check_table(blob, index, table, f"{name} ({family})")
        rgb[name] = table[:, :3].astype("uint8").tobytes()
        counts[family] += 1
    check_additional_references(blob, names)
    for filename, expected in generate(rgb).items():
        if (OUT / filename).read_bytes() != expected:
            raise SystemExit(f"Embedded data mismatch: {filename}")
    print(f"Matched {len(names)} tables: {dict(counts)}")


if __name__ == "__main__":
    main()
