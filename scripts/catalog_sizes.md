# Catalog size measurements for cmaps#69

Bytes, raw / gzip-9. The baseline is v0.1.1 (`946ff5c`). Both full builds
enable `catalog` alone. The subset enables only `core`. All three include
the generated identity ramp.

| Artifact | v0.1.1 (212 maps) | Deduplicated (212 maps) | Core (21 maps) |
|---|---:|---:|---:|
| Embedded palette files | 216,064 | 82,018 | 5,567 |
| Native release rlib | 2,158,032 / 427,557 | 1,054,496 / 387,263 | 749,960 / 309,215 |
| wasm32 release rlib | 2,123,102 / 410,042 | 1,011,138 / 365,961 | 707,782 / 287,438 |
| wasm32 object, one codegen unit | 356,981 / 61,949 | 230,412 / 54,762 | 121,319 / 36,961 |
| Linked WASM | 257,302 / 39,694 | 127,748 / 32,294 | 41,968 / 16,844 |
| Linked WASM after wasm-opt -O3 | 173,138 / 42,276 | 109,292 / 33,099 | 37,282 / 15,996 |

The probe exports a function taking a runtime map index and sample value.
It reads the canonical name, parses it and returns the packed RGBA word.
This keeps lookup and all enabled LUTs reachable. The optimized probe saves
9,177 compressed bytes with the complete catalog and 26,280 with core.
These are standalone probe results. Final application size depends on the
other code linked into the consumer. Binaryen reduced raw bytes but increased
compressed bytes for both full builds.

## Reproduction

Run from the repository root with Rust 1.95.0 (59807616e), host
`aarch64-apple-darwin`, target `wasm32-unknown-unknown`, Binaryen 134 and
Apple gzip 487.40.2 (`gzip -9n`). The script uses the existing Cargo home.
Archive metadata includes source paths, so rlib sizes can vary by checkout
directory. The original archives were measured in the same worktree before
editing. The baseline single-object build used a clean archive of that tag.

```sh
probe="$PWD/scripts/measure_catalog.sh"
baseline=$(mktemp -d)
git archive v0.1.1 | tar -x -C "$baseline"
(cd "$baseline" && sh "$probe" catalog)
sh "$probe" catalog
sh "$probe" core
```

The test-only recording in `tests/data/catalog.rgba` is the concatenation of
each original `ColormapName::ALL` LUT's 256 little-endian `rgba_u32()` words,
in the order in `catalog_names.txt`. The generator never writes these files.
Run `cargo test --test catalog_oracle` to compare all 217,088 bytes.
