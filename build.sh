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
parts = {"/*WASM*/": base64.b64encode(wasm).decode(), "/*MP4*/": open("web/mp4.js", encoding="utf-8").read()}
for mark, content in parts.items():
    assert page.count(mark) == 1
    page = page.replace(mark, content)
open("lrec-player.html", "w", encoding="utf-8").write(page)
print("lrec-player.html", len(page) // 1024, "KB")
PY
