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

echo "==> 3. Running cargo test (including 4-table physics soak)..."
cargo test
cargo test --test physics_soak -- --nocapture

echo "==> 4. Running cargo clippy (host)..."
cargo clippy --all-targets -- -D warnings

echo "==> 5. Running cargo clippy (wasm32)..."
cargo clippy --target wasm32-unknown-unknown -- -D warnings

echo "==> 6. Building optimized web bundle..."
./scripts/build_web.sh

echo "==> ALL CHECKS PASSED."
