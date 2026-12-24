#!/bin/sh
# Compiles the app's editor, engraver, agent tools and sound to WebAssembly: site/dist/engine.wasm.
# Needs Blood, and a clang and wasm-ld of the same LLVM version (BLOOD_CC, BLOOD_WASM_LD).
set -eu
site=$(cd "$(dirname "$0")" && pwd)
work="$site/../target/site-engine"
mkdir -p "$work" "$site/dist"
for package in core engrave instrument mcp schema sound; do
    rsync -a --delete --exclude '*_tests.blood' "$site/../blood/$package/" "$work/$package/"
    # The tests stay behind, and what only they need with them.
    sed -i.bak '/^ *test_deps:/d' "$work/$package/package.blood" && rm "$work/$package/package.blood.bak"
done
rsync -a --delete "$site/engine/" "$work/web/"
cp "$site/engine-instrument/mul_add.blood" "$work/instrument/"
sed -i.bak -e 's/std\.simd\.f64x2\.fma(/pair_mul_add(/g' -e 's/\.fma(/.mul_add(/g' "$work"/instrument/*.blood
rm "$work"/instrument/*.bak
printf 'Workspace { members: ["core", "engrave", "instrument", "mcp", "schema", "sound", "web"] }\n' > "$work/workspace.blood"
llvm=/opt/homebrew/opt/llvm@22/bin/clang
if [ -z "${BLOOD_CC:-}" ] && [ -x "$llvm" ]; then export BLOOD_CC="$llvm"; fi
cd "$work"
blood build web --release --target wasm32-unknown-unknown --emit cdylib -o "$site/dist/engine.wasm"
