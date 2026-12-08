#!/usr/bin/env bash
# Builds the web version into dist/web (static files: serve them from any web server).
#
# Usage: scripts/build-web.sh [OUT_DIR]   (PROFILE=<cargo profile>, default wasm-release)
#
# Needs: the wasm32-unknown-unknown target (`rustup target add wasm32-unknown-unknown`)
# and wasm-bindgen-cli matching the wasm-bindgen version in Cargo.lock
# (`cargo install wasm-bindgen-cli --version <x.y.z> --locked`). wasm-opt from binaryen
# 116 or newer is used if installed (NO_WASM_OPT=1 skips it); it shrinks the raw file
# about 9% but not the gzipped one, so it is optional.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out="${1:-$root/dist/web}"
profile="${PROFILE:-wasm-release}"

cd "$root"
cargo build -p key-tester-web --target wasm32-unknown-unknown --profile "$profile"
target_dir="$(cargo metadata --format-version 1 --no-deps | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p')"
wasm="$target_dir/wasm32-unknown-unknown/$profile/key_tester_web.wasm"

# Replace only our own files: refuse a non-empty directory that isn't a previous build.
static=(index.html main.js style.css favicon.svg)
files=("${static[@]}" key_tester_web.js key_tester_web_bg.wasm)
if [ -d "$out" ] && [ -n "$(ls -A "$out")" ] && [ ! -f "$out/key_tester_web.js" ]; then
  echo "error: $out is not empty and is not a previous web build; choose another directory" >&2
  exit 1
fi
mkdir -p "$out"
for f in "${files[@]}"; do rm -f "$out/$f"; done
wasm-bindgen "$wasm" --out-dir "$out" --target web --no-typescript --remove-name-section --remove-producers-section
# Older binaryen releases corrupt the reference-types tables wasm-bindgen emits.
wasm_opt_version="$( (wasm-opt --version 2>/dev/null || true) | sed -n 's/^wasm-opt version \([0-9]*\).*/\1/p')"
if [ -z "${NO_WASM_OPT:-}" ] && [ "${wasm_opt_version:-0}" -ge 116 ]; then
  wasm-opt -Oz --enable-reference-types --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals --enable-multivalue \
    "$out/key_tester_web_bg.wasm" -o "$out/key_tester_web_bg.wasm"
fi
for f in "${static[@]}"; do cp "crates/key-tester-web/static/$f" "$out/"; done
echo "built $out:"
ls -l "$out"
