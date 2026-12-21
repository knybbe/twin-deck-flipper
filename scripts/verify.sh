#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

echo "==> 1. Module boundary checks..."
if grep -rnE '\b(wgpu|web_sys|js_sys|wasm_bindgen|glam)\b' src/physics src/tables src/game; then
  echo "ERROR: Forbidden dependency found in src/physics, src/tables, or src/game!"
  exit 1
fi
if grep -rlE '\bwgpu\b' src | grep -v '^src/render/gpu/' | grep -v '^src/lib.rs$'; then
  echo "ERROR: wgpu referenced outside src/render/gpu/!"
  exit 1
fi
echo "    Boundaries OK."

echo "==> 2. Checking zero '%' in UI text..."
if grep -rn '%' web/index.html web/js/; then
  echo "ERROR: Found '%' character in UI text!"
  exit 1
fi
echo "    Zero '%' OK."

echo "==> 3. Checking playfield WebP assets..."
for slug in sauna-frost orbital-foundry archipelago-express canyon-vault; do
  if ! test -s "web/assets/playfields/${slug}.webp"; then
    echo "ERROR: Missing or empty asset web/assets/playfields/${slug}.webp!"
    exit 1
  fi
done
echo "    Playfield assets OK."

echo "==> 4. Running cargo test..."
cargo test

echo "==> 5. Running gameplay_analysis (--release)..."
cargo test --release --test gameplay_analysis -- --nocapture

echo "==> 6. Running cargo clippy (host + wasm32)..."
cargo clippy --all-targets -- -D warnings
cargo clippy --target wasm32-unknown-unknown -- -D warnings

echo "==> 7. Building optimized web bundle..."
./scripts/build_web.sh

echo "==> 8. Running Playwright e2e gate (shots-040/)..."
OUT_DIR=shots-040 node tests/e2e-gate.mjs

echo "==> ALL CHECKS PASSED."
