#!/usr/bin/env bash
set -euo pipefail

# build-sing-box.sh — Build slim Windows x64/arm64 sing-box.exe for Lino Browser.
# Works natively on Windows (Git Bash / MSYS2) and via cross-compilation on macOS/Linux.

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"

SING_BOX_VERSION="${SING_BOX_VERSION:-1.14.7}"
SING_BOX_REF="${SING_BOX_REF:-v${SING_BOX_VERSION}}"
SING_BOX_TAGS="${SING_BOX_TAGS:-with_quic,with_utls,with_clash_api}"
TARGET_ARCH="${TARGET_ARCH:-amd64}"
case "$TARGET_ARCH" in
    amd64|x86_64|x64) GO_ARCH="amd64" ;;
    arm64)            GO_ARCH="arm64" ;;
    *) echo "Error: Unsupported TARGET_ARCH '${TARGET_ARCH}' (expected amd64 or arm64)." >&2; exit 1 ;;
esac
OUT_BIN="${OUT_BIN:-$ROOT_DIR/resources/bin/sing-box.exe}"

if ! command -v go >/dev/null 2>&1; then
    echo "Error: Go toolchain not found in PATH." >&2
    exit 1
fi

TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/lino-sing-box-win.XXXXXX")"
trap 'rm -rf "$TMP_DIR"' EXIT

echo "Cloning sagernet/sing-box (${SING_BOX_REF})..."
git clone --depth 1 --branch "${SING_BOX_REF}" https://github.com/SagerNet/sing-box.git "$TMP_DIR/src"

mkdir -p "$(dirname "$OUT_BIN")"
TMP_OUT="$TMP_DIR/sing-box-windows-${GO_ARCH}.exe"

echo "Building slim windows/${GO_ARCH} sing-box v${SING_BOX_VERSION} (tags: ${SING_BOX_TAGS})..."
(
    cd "$TMP_DIR/src"
    CGO_ENABLED=0 GOOS=windows GOARCH="${GO_ARCH}" \
        go build -trimpath \
        -tags "${SING_BOX_TAGS}" \
        -ldflags="-s -w -buildid= -X github.com/sagernet/sing-box/constant.Version=${SING_BOX_VERSION}" \
        -o "$TMP_OUT" \
        ./cmd/sing-box
)

mv -f "$TMP_OUT" "$OUT_BIN"
ls -lh "$OUT_BIN"
echo "Installed slim windows/${GO_ARCH} sing-box to ${OUT_BIN}"
