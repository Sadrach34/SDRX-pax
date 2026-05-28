#!/usr/bin/env bash
set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

echo "pax: building release binary..."
cargo build --release --manifest-path "$SCRIPT_DIR/Cargo.toml"

ln -sf "$SCRIPT_DIR/target/release/pax" "$HOME/.local/bin/pax"
echo "pax installed → ~/.local/bin/pax"
