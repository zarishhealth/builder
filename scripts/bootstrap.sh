#!/bin/sh
# Check that the tools this repository needs are present and build the workspace.
set -eu

missing=0
for tool in cargo rustup git; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "missing tool: $tool" >&2
    missing=1
  fi
done
if [ "$missing" -ne 0 ]; then
  exit 1
fi

# rust-toolchain.toml selects the pinned toolchain; rustup installs it on first use.
rustup show active-toolchain
cargo build --workspace --locked
echo "bootstrap complete"
