#!/usr/bin/env python3
# /// script
# requires-python = ">=3.10"
# dependencies = ["rio-tiler==9.4.14", "color-operations==0.4.0", "numpy"]
# ///
"""
Differential oracle: record what `rio_tiler.colormap.apply_cmap` (rio-tiler 9.4.14,
color-operations 0.4.0) does, as `tests/data/apply_cmap_oracle.txt`.

`tests/apply_cmap_oracle.rs` replays that file against `cmaps` with plain `cargo test`
(no Python, no network). CI (`.github/workflows/oracle.yml`, weekly and on push) re-runs
this script with `--check`, so the fixture cannot drift from the pinned upstream.

Sections (one case per line, fields separated by `|`):
  named <name> | RGBA of apply_cmap on the 256 byte values       (every catalog name)
  discrete <k:rgba,...> | <probe keys> | RGBA per probe            (apply_cmap, dict colormap)
  intervals <lo:hi:rgba,...> | <probe values> | RGBA per probe     (apply_cmap, sequence colormap)
  linear <k:rgba,...> | <probe keys> | RGBA per probe              (exact-rational sRGB ramp)
  rescale <min>,<max> | <probe values> | byte index per probe      (exact-rational rescale)

rio-tiler has no linear ramp or rescale primitive of its own (TiTiler builds them), so those
two sections are an exact rational-arithmetic reference of the documented semantics:
round-half-up per channel, clamped ends; truncating `uint8` cast after clamping to 0..=255.
The Rust side allows 1 LSB of slack on linear ramps (f32 lerp); everything else is exact.

Usage:  uv run scripts/gen_apply_cmap_oracle.py           # rewrite the fixture
        uv run scripts/gen_apply_cmap_oracle.py --check   # fail if the fixture is stale
"""

from __future__ import annotations

import argparse
import math
import sys
from fractions import Fraction
from pathlib import Path

import numpy as np
import rio_tiler
from rio_tiler.colormap import apply_cmap, cmap

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "tests/data/apply_cmap_oracle.txt"
assert rio_tiler.__version__ == "9.4.14", rio_tiler.__version__

MAXF = sys.float_info.max
TINY = 5e-324


def hexc(c):
    return "".join(f"{int(v):02x}" for v in c)


def fl(x):
    return repr(float(x))


def apply(data, cm):
    out, mask = apply_cmap(np.asarray(data, dtype="float64").reshape(1, 1, -1), cm)
    rgba = np.concatenate([out, mask[None]], axis=0)[:, 0, :].T  # (n, 4)
    return rgba


def probe_line(entries_txt, probes, rgba):
    return f"{entries_txt}|{','.join(fl(p) for p in probes)}|{''.join(hexc(c) for c in rgba)}"


def named():
    for name in sorted(cmap.list()):
        table = cmap.get(name)
        assert len(table) == 256
        rgba = [table[i] for i in range(256)]
        # Go through apply_cmap on a real uint8 raster, as rio-tiler does.
        data = np.arange(256, dtype="uint8").reshape(1, 1, 256)
        out, mask = apply_cmap(data, table)
        got = np.concatenate([out, mask[None]], axis=0)[:, 0, :].T
        assert [tuple(map(int, g)) for g in got] == [tuple(map(int, c)) for c in rgba], name
        yield f"named {name}|{''.join(hexc(c) for c in got)}"


def discrete():
    cases = [
        # byte classes, unmapped keys are transparent black (nodata)
        {0: (0, 0, 0, 0), 1: (255, 255, 255, 255), 2: (255, 0, 0, 255), 3: (255, 255, 0, 128)},
        # keys outside 0..=255 and negative keys
        {-5: (1, 2, 3, 255), 255: (9, 9, 9, 255), 256: (7, 8, 9, 255), 65535: (4, 4, 4, 4),
         10**12: (5, 6, 7, 8), -(10**12): (8, 7, 6, 5)},
        # a single class at 0 (zero is also what unmapped pixels decode to)
        {0: (10, 20, 30, 255)},
    ]
    probes = [-(10**12), -6.0, -5.0, -0.0, 0.0, 0.5, 1.0, 1.5, 2.0, 3.0, 4.0, 254.0, 255.0, 255.5,
              256.0, 257.0, 65535.0, 65536.0, 10**12, 2.0**53, float("nan"), float("inf"),
              float("-inf"), 9.3e18, -9.3e18, MAXF, -MAXF]
    for cm in cases:
        entries = ",".join(f"{k}:{hexc(v)}" for k, v in cm.items())
        yield "discrete " + probe_line(entries, probes, apply(probes, cm))


def intervals():
    inf = float("inf")
    cases = [
        [((0, 1), (0, 0, 0, 0)), ((1, 2), (255, 255, 255, 255)), ((2, 3), (255, 0, 0, 255)),
         ((3, 4), (255, 255, 0, 255))],
        # overlap: the last span wins; open-ended spans
        [((-inf, 0), (1, 1, 1, 255)), ((0, inf), (2, 2, 2, 255)), ((10, 20), (3, 3, 3, 255)),
         ((15, 25), (4, 4, 4, 4))],
        # extreme finite bounds
        [((-MAXF, MAXF), (9, 9, 9, 255)), ((-0.5, 0.5), (8, 8, 8, 8))],
        # empty and reversed spans match nothing
        [((5, 5), (1, 2, 3, 4)), ((9, 3), (5, 6, 7, 8))],
    ]
    probes = [-inf, -MAXF, -1.0, -0.5, -TINY, -0.0, 0.0, TINY, 0.5, 1.0, 1.5, 2.0, 3.0, 3.999999,
              4.0, 5.0, 9.0, 10.0, 14.999, 15.0, 19.999, 20.0, 24.999, 25.0, MAXF, inf, float("nan")]
    for cm in cases:
        entries = ",".join(f"{fl(lo)}:{fl(hi)}:{hexc(v)}" for (lo, hi), v in cm)
        yield "intervals " + probe_line(entries, probes, apply(probes, cm))


def rnd(fr: Fraction) -> int:
    return math.floor(fr + Fraction(1, 2))


def linear_ref(stops, x):
    stops = sorted(stops, key=lambda s: s[0])
    if x <= stops[0][0]:
        return stops[0][1]
    if x >= stops[-1][0]:
        return stops[-1][1]
    for (k0, c0), (k1, c1) in zip(stops, stops[1:]):
        if k0 <= x < k1:
            t = (Fraction(x) - Fraction(k0)) / (Fraction(k1) - Fraction(k0))
            return tuple(rnd(Fraction(a) + t * (b - a)) for a, b in zip(c0, c1))
    raise AssertionError


def linear():
    cases = [
        [(0.0, (0, 0, 255, 255)), (1000.0, (255, 0, 0, 255))],
        [(0.0, (0, 0, 255, 255)), (5.0, (0, 255, 0, 0)), (10.0, (255, 0, 0, 255))],
        [(-3e38, (0, 0, 0, 255)), (3e38, (255, 255, 255, 255))],
        [(-MAXF, (0, 0, 0, 255)), (MAXF, (255, 255, 255, 255))],
        [(16777216.0, (0, 0, 0, 255)), (16777218.0, (255, 255, 255, 255))],
        [(0.0, (0, 0, 0, 255)), (TINY * 4, (255, 255, 255, 255))],
        [(-1.0, (10, 20, 30, 40)), (-0.0, (200, 100, 50, 25)), (1.0, (0, 0, 0, 0))],
        [(7.0, (1, 2, 3, 4))],
    ]
    for stops in cases:
        ks = sorted(s[0] for s in stops)
        mids = [(a / 2 + b / 2) for a, b in zip(ks, ks[1:])]
        probes = [-math.inf, -MAXF, -1e38, *ks, *mids, 0.0, 1.0, 2.5, 250.0, 500.0, 999.0, 1e38,
                  *(k + 1e-3 for k in ks if abs(k) < 1e6), MAXF, math.inf]
        probes += [ks[0] + (ks[-1] - ks[0]) * f for f in (0.25, 0.5, 0.75)] if len(ks) > 1 else []
        probes = list(dict.fromkeys(p for p in probes if not math.isnan(p)))
        entries = ",".join(f"{fl(k)}:{hexc(c)}" for k, c in stops)
        rgba = [linear_ref(stops, p) for p in probes]
        yield "linear " + probe_line(entries, probes, rgba)


def rescale():
    cases = [(0.0, 1000.0), (0.0, 255.0), (-1.0, 1.0), (1000.0, 0.0), (5.0, 5.0), (-MAXF, MAXF),
             (-3e38, 3e38), (0.0, TINY * 8), (-0.5, 0.5), (0.0, 1.0)]
    for lo, hi in cases:
        probes = [-math.inf, -MAXF, lo, hi, (lo + hi) / 2, lo - 1, hi + 1, 0.0, 1.0, 0.5,
                  lo + (hi - lo) * 0.25, 1e-9, 999.0, 254.0 / 255.0, MAXF, math.inf]
        probes = list(dict.fromkeys(probes))
        outs = []
        for v in probes:
            if lo == hi:
                outs.append(0)
            elif math.isinf(v):
                outs.append(255 if (v > 0) == (hi > lo) else 0)
            else:
                f = (Fraction(v) - Fraction(lo)) / (Fraction(hi) - Fraction(lo)) * 255
                outs.append(int(min(max(f, 0), 255)))  # truncate toward zero
        yield f"rescale {fl(lo)},{fl(hi)}|{','.join(fl(p) for p in probes)}|{','.join(map(str, outs))}"


def build() -> str:
    header = (
        f"# rio-tiler {rio_tiler.__version__} apply_cmap oracle; "
        "regenerate with scripts/gen_apply_cmap_oracle.py\n"
    )
    lines = [*named(), *discrete(), *intervals(), *linear(), *rescale()]
    return header + "\n".join(lines) + "\n"


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--check", action="store_true")
    text = build()
    if ap.parse_args().check:
        if OUT.read_text() != text:
            sys.exit(f"{OUT} is stale; run: uv run scripts/gen_apply_cmap_oracle.py")
        print("fixture is up to date")
    else:
        OUT.write_text(text)
        print(f"wrote {OUT} ({len(text)} bytes)")
