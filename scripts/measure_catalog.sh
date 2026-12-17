#!/bin/sh
# Run from the crate root, e.g. sh scripts/measure_catalog.sh core
set -eu
feature=${1:-catalog}
export CARGO_TARGET_DIR="$PWD/target"
target=wasm32-unknown-unknown
out=target/$target/release
cargo build --release --no-default-features --features "$feature"
cargo build --release --no-default-features --features "$feature" --target "$target"
# Keep all enabled names and their actual LUTs live in a linked consumer.
rustc --edition=2024 --crate-type=cdylib --target "$target" -O -C strip=symbols \
    --extern cmaps="$out/libcmaps.rlib" -o "$out/probe.wasm" - <<'RS'
#[unsafe(no_mangle)]
pub fn sample(index: usize, value: u8) -> u32 {
    let name = cmaps::ColormapName::ALL[index].as_str();
    name.parse::<cmaps::ColormapName>().unwrap().lut().rgba_u32()[value as usize]
}
RS
wasm-opt --all-features -O3 "$out/probe.wasm" -o "$out/opt.wasm"
# Separate target directory keeps the ordinary release rlib unchanged.
cargo rustc --release --no-default-features --features "$feature" --target "$target" \
    --target-dir target/objects --lib -- -C codegen-units=1 --emit=obj="$PWD/$out/cmaps.o"
for file in target/release/libcmaps.rlib "$out/libcmaps.rlib" "$out/cmaps.o" \
            "$out/probe.wasm" "$out/opt.wasm"; do
    echo "$feature $file $(wc -c < "$file") raw $(gzip -9n < "$file" | wc -c) gzip"
done
