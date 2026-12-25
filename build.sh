#!/bin/sh
# Builds target/release/lrec (command line) and lrec-player.html (browser player).
set -e
cd "$(dirname "$0")"
# Keep the builder's home folder and user name out of the published files.
export RUSTFLAGS="--remap-path-prefix=$HOME=/build"
cargo build --release -p lrec
cargo build --release -p lrec-wasm --target wasm32-unknown-unknown
python3 - <<'PY'
import base64
wasm = open("target/wasm32-unknown-unknown/release/lrec_wasm.wasm", "rb").read()
page = open("web/player.html", encoding="utf-8").read()
assert page.count("/*WASM*/") == 1
page = page.replace("/*WASM*/", base64.b64encode(wasm).decode())
open("lrec-player.html", "w", encoding="utf-8").write(page)
print("lrec-player.html", len(page) // 1024, "KB")
PY
