#!/usr/bin/env python3
# /// script
# requires-python = ">=3.12"
# dependencies = ["rio-tiler==9.4.14", "color-operations==0.4.0", "numpy==2.5.5"]
# ///
"""Record rio-tiler's rio-color formulas for src/color_formula/rio_tests.rs.

Run `uv run scripts/gen_color_formula_oracle.py` to regenerate, or add --check
to compare the entire recording without writing it.
"""

import argparse
from importlib.metadata import version
from pathlib import Path

import numpy as np
from rio_tiler.models import ImageData

OUT = Path(__file__).resolve().parent.parent / "tests/data/color_formula_rio.txt"

LUT = (
    "gamma r 2",
    "gamma rgb 1.5",
    "gamma rgb 0.6",
    "sigmoidal rgb 10 0.5",
    "sigmoidal rgb -5 0.3",
    "sigmoidal rgb 20 0",
    "gamma rgb 1.2 sigmoidal rgb 15 0.35",
    "gamma r 2 gamma g 0.7",
    "gamma 12 1.3",
)
GRID = (
    "saturation 1.7",
    "saturation 0.5",
    "gamma rgb 3.5 saturation 1.7 sigmoidal rgb 15 0.35",
    "saturation 1.2 gamma rgb 1.5",
)


def record(formulas, pixels):
    for formula in formulas:
        image = ImageData(pixels.copy())
        image.apply_color_formula(formula)
        yield "|".join([formula, *(band.tobytes().hex() for band in image.data)])


def build() -> bytes:
    ramp = np.tile(np.arange(256, dtype=np.uint8), (3, 1, 1))
    grid = np.indices((16, 16, 16), dtype=np.uint8).reshape(3, 1, -1) * 17
    lines = [
        f"# color-operations {version('color-operations')} (rio-tiler {version('rio-tiler')}) "
        "applied as rio-tiler applies a color_formula:",
        "# each operation from bytes (to_math_type) back to bytes (scale_dtype). One line a formula:",
        "# the formula, then the R, G and B bytes of every pixel of the input below, in hex.",
        "lut: every byte on every channel",
        *record(LUT, ramp),
        "grid: the 4096 colours of 16 levels (0, 17, .., 255) a channel, red slowest",
        *record(GRID, grid),
    ]
    return ("\n".join(lines) + "\n").encode("ascii")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    data = build()
    if args.check:
        if not OUT.is_file() or OUT.read_bytes() != data:
            raise SystemExit(f"{OUT} missing or stale. Run uv run scripts/gen_color_formula_oracle.py")
        print("fixture is up to date")
    else:
        OUT.write_bytes(data)
        print(f"wrote {OUT} ({len(data)} bytes)")
