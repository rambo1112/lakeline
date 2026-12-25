#!/usr/bin/env bash
set -euo pipefail
mkdir -p client/dist
cp client/index.html web/client.js web/client_bg.wasm.gz client/dist/
gzip -dc web/client_bg.wasm.gz > client/dist/client_bg.wasm
cargo build --locked --release -p server
