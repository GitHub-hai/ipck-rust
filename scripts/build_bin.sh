#!/bin/bash
# Build ipck for Linux AMD64, Linux ARM64 and Windows AMD64.
set -uo pipefail
export PYTHONUNBUFFERED=1

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT_DIR"

VERSION="${VERSION:-$(git describe --tags --always 2>/dev/null || echo dev)}"
BUILD_DATE="${BUILD_DATE:-$(date +%Y-%m-%d)}"
OUTDIR="${OUTDIR:-bin}"

mkdir -p "$OUTDIR"

echo "========================================"
echo "Building ipck"
echo "Version: $VERSION"
echo "Date:    $BUILD_DATE"
echo "Output:  $OUTDIR"
echo "========================================"

SUCCESS=()
FAILED=()

build() {
    local target="$1"
    local artifact="$2"
    local binary="$3"

    echo
    echo ">>> Building $target"

    if ! rustup target list --installed | grep -qx "$target"; then
        echo "ERROR: Rust target not installed: $target"
        FAILED+=("$target")
        return
    fi

    if IPCK_VERSION="$VERSION" IPCK_UPDATE_TIME="$BUILD_DATE" \
        cargo build --release --locked --target "$target"; then

        local src="target/$target/release/$binary"

        if [[ -f "$src" ]]; then
            cp "$src" "$OUTDIR/$artifact"
            echo "SUCCESS: $OUTDIR/$artifact"
            SUCCESS+=("$target")
        else
            echo "ERROR: Binary not found: $src"
            FAILED+=("$target")
        fi
    else
        echo "ERROR: Build failed: $target"
        FAILED+=("$target")
    fi
}

# Linux AMD64 - musl static
build x86_64-unknown-linux-musl \
      ipck-linux-amd64 ipck

# Linux ARM64 - musl static
build aarch64-unknown-linux-musl \
      ipck-linux-arm64 ipck

# Windows AMD64 - GNU
build x86_64-pc-windows-gnu \
      ipck-windows-amd64.exe ipck.exe

echo
echo "========================================"
echo "Build summary"
echo "========================================"

echo "SUCCESS: ${#SUCCESS[@]}"
for item in "${SUCCESS[@]}"; do
    echo "  [OK] $item"
done

echo "FAILED: ${#FAILED[@]}"
for item in "${FAILED[@]}"; do
    echo "  [FAIL] $item"
done

echo
echo "Output files:"
ls -lh "$OUTDIR"

if [[ ${#FAILED[@]} -gt 0 ]]; then
    exit 1
fi

echo
echo "All builds completed successfully!"
