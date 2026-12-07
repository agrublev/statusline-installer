#!/bin/bash
# Builds the Rust status line for every platform the mod ships, into bin/:
#   statusline-darwin           universal (Intel + Apple silicon), on macOS
#   statusline-linux-x86_64     static (musl), in Docker
#   statusline-linux-aarch64    static (musl), in Docker
# Then checks the host binary against the recorded behavior of
# scripts/statusline-command.sh (rust-anything app replay), when installed.
#
# Usage: scripts/build-binaries.sh [darwin] [linux]   (default: both)
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CRATE="$ROOT/rust/app"
OUT="$ROOT/bin"
LINUX_IMAGE="rust:1-alpine"
export MACOSX_DEPLOYMENT_TARGET=11.0
# Keep local paths (the cargo registry under $HOME, the repo) out of the binaries.
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=~ --remap-path-prefix=$ROOT=."
export RUST_ANYTHING_REPO=.  # the fallback's repo root, baked in; not a local path

targets=("$@")
[ ${#targets[@]} -eq 0 ] && targets=(darwin linux)
mkdir -p "$OUT"

smoke() { # Runs a binary on the sample input; fails when it prints nothing.
  local line
  line=$("$@" < "$ROOT/sample.json")
  [ -n "$line" ] || { echo "error: $* printed nothing" >&2; return 1; }
}

build_darwin() {
  local slices=()
  for triple in x86_64-apple-darwin aarch64-apple-darwin; do
    rustup target add "$triple" >/dev/null
    cargo build --release --locked --manifest-path "$CRATE/Cargo.toml" --target "$triple"
    slices+=("$CRATE/target/$triple/release/statusline")
  done
  lipo -create "${slices[@]}" -output "$OUT/statusline-darwin"
  chmod 755 "$OUT/statusline-darwin"
  [ "$(uname -s)" = Darwin ] && smoke "$OUT/statusline-darwin"
  echo "built bin/statusline-darwin ($(lipo -archs "$OUT/statusline-darwin"))"
}

build_linux() {
  command -v docker >/dev/null || { echo "error: Docker is needed for Linux builds" >&2; exit 1; }
  for arch in x86_64 aarch64; do
    local platform="linux/amd64"
    [ "$arch" = aarch64 ] && platform="linux/arm64"
    docker run --rm --platform "$platform" -v "$CRATE":/src -w /src \
      -e CARGO_TARGET_DIR="/src/target/linux-$arch" "$LINUX_IMAGE" \
      sh -c 'apk add --no-cache musl-dev >/dev/null && cargo build --release --locked'
    cp "$CRATE/target/linux-$arch/release/statusline" "$OUT/statusline-linux-$arch"
    chmod 755 "$OUT/statusline-linux-$arch"
    smoke docker run --rm -i --platform "$platform" -v "$OUT":/bin-out:ro alpine \
      "/bin-out/statusline-linux-$arch"
    echo "built bin/statusline-linux-$arch"
  done
}

for target in "${targets[@]}"; do
  case "$target" in
    darwin) build_darwin ;;
    linux) build_linux ;;
    *) echo "error: unknown target '$target' (darwin, linux)" >&2; exit 2 ;;
  esac
done

if command -v rust-anything >/dev/null && [ -x "$OUT/statusline-darwin" ] && [ "$(uname -s)" = Darwin ]; then
  # The recordings are the default look: keep any statusline.json out of it.
  STATUSLINE_CONFIG=/nonexistent/statusline.json \
    rust-anything app replay "$ROOT" --build "$OUT/statusline-darwin"
else
  echo "note: skipped the replay check (needs macOS and rust-anything)"
fi
