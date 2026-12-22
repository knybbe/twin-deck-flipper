#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

echo "==> Building release WASM (wasm32-unknown-unknown)..."
cargo build --release --target wasm32-unknown-unknown

rm -rf site
mkdir -p site/pkg

echo "==> Running wasm-bindgen..."
${WASM_BINDGEN:-$(command -v wasm-bindgen || echo /opt/homebrew/bin/wasm-bindgen)} \
  --target web \
  --no-typescript \
  --out-dir site/pkg \
  target/wasm32-unknown-unknown/release/twin_deck_flipper.wasm

WASM_OPT="${WASM_OPT:-$(command -v wasm-opt || echo /opt/homebrew/bin/wasm-opt)}"
if [ -x "$WASM_OPT" ]; then
  echo "==> Optimizing WASM with wasm-opt -Oz..."
  "$WASM_OPT" -Oz \
    --enable-bulk-memory \
    --enable-nontrapping-float-to-int \
    --enable-sign-ext \
    --enable-mutable-globals \
    site/pkg/twin_deck_flipper_bg.wasm \
    -o site/pkg/twin_deck_flipper_bg.wasm
fi

echo "==> Copying web overlay into site/..."
cp -R web/* site/
touch site/.nojekyll

RAW_BYTES=$(wc -c < site/pkg/twin_deck_flipper_bg.wasm | tr -d ' ')
GZIP_BYTES=$(gzip -c site/pkg/twin_deck_flipper_bg.wasm | wc -c | tr -d ' ')
echo "==> site/ ready! WASM raw: ${RAW_BYTES} bytes, gzip: ${GZIP_BYTES} bytes"
