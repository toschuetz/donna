#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
LAUNCH_AGENTS="$HOME/Library/LaunchAgents"

install_plist() {
    local name="$1"
    local src="$SCRIPT_DIR/$name"
    local dst="$LAUNCH_AGENTS/$name"

    cp "$src" "$dst"
    launchctl unload "$dst" 2>/dev/null || true
    launchctl load "$dst"
    echo "installed: $name"
}

mkdir -p "$LAUNCH_AGENTS"

# Build and install donna binary
cargo build --locked --release --manifest-path "$SCRIPT_DIR/../Cargo.toml"
cp "$SCRIPT_DIR/../target/release/donna" "$HOME/.cargo/bin/donna"
echo "installed: donna binary"

# Install LaunchAgents
install_plist com.ollama.serve.plist
install_plist com.ollama.preload.plist
install_plist com.donna.app.plist

echo ""
echo "Done. Ollama and Donna will start automatically on next login."
echo "Router model (qwen2.5:0.5b) will be preloaded; llama3.3 loads on demand."
