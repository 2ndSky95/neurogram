#!/bin/sh
# Linux and macOS: builds the service and puts it where the program's build expects it
# (next to the other build results, with the system's name attached). Then: cd app && cargo tauri build
set -e
cd "$(dirname "$0")/.."
cargo build --release --locked -p neurogram-kern --no-default-features --features rechnen
cp target/release/ngr "target/release/ngr-$(rustc -vV | sed -n 's/^host: //p')"
