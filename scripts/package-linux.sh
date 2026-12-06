#!/bin/sh
# Builds the .deb (on Debian/Ubuntu) or .rpm (on Fedora) into dist/, then
# installs it and runs a headless smoke test. Meant to run in a clean
# container of the oldest release the package should support; CI does this.
#
#   scripts/package-linux.sh deb|rpm [--no-smoke-test]
#
# To run it locally without touching your system, use a container, e.g.:
#   docker run --rm -v "$PWD:/src:ro" -v "$PWD/dist:/out" debian:trixie \
#     sh -c 'cp -a /src /build && cd /build && scripts/package-linux.sh deb && cp dist/* /out/'
set -eu
kind=${1:?usage: package-linux.sh deb|rpm}
cd "$(dirname "$0")/.."

CARGO_DEB_VERSION=3.8.0
CARGO_GENERATE_RPM_VERSION=0.21.1

sudo_() { if [ "$(id -u)" = 0 ]; then "$@"; else sudo "$@"; fi; }

echo "== Installing build dependencies"
case $kind in
deb)
    export DEBIAN_FRONTEND=noninteractive
    sudo_ apt-get update -qq
    sudo_ apt-get install -y -qq build-essential pkg-config curl ca-certificates dpkg-dev file \
        qt6-base-dev qt6-declarative-dev >/dev/null
    ;;
rpm)
    sudo_ dnf install -y -q gcc gcc-c++ make pkgconf curl ca-certificates rpm-build file \
        qt6-qtbase-devel qt6-qtdeclarative-devel >/dev/null
    ;;
*) echo "unknown package kind: $kind" >&2; exit 2 ;;
esac
export QMAKE=$(command -v qmake6 || ls /usr/lib/qt6/bin/qmake /usr/lib64/qt6/bin/qmake 2>/dev/null | head -1)
echo "QMAKE=$QMAKE ($($QMAKE -query QT_VERSION))"

if ! command -v cargo >/dev/null; then
    echo "== Installing Rust"
    curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal >/dev/null
    . "$HOME/.cargo/env"
fi

echo "== Building"
cargo build --release --locked
scripts/fetch-arm.sh

mkdir -p dist
case $kind in
deb)
    cargo install --locked "cargo-deb@$CARGO_DEB_VERSION" >/dev/null 2>&1
    cargo deb --no-build --locked --output dist/
    pkg=$(ls -t dist/*.deb | head -1)
    dpkg-deb -I "$pkg" | sed -n '/Depends/p'
    ;;
rpm)
    cargo install --locked "cargo-generate-rpm@$CARGO_GENERATE_RPM_VERSION" >/dev/null 2>&1
    cargo generate-rpm --output dist/
    pkg=$(ls -t dist/*.rpm | head -1)
    rpm -qpR "$pkg" | grep -v '^rpmlib' | tr '\n' ' '; echo
    ;;
esac
echo "Built $pkg"

[ "${2:-}" = "--no-smoke-test" ] && exit 0

echo "== Smoke test: install the package and run arm-gui headless"
case $kind in
deb) sudo_ apt-get install -y -qq "./$pkg" >/dev/null ;;
rpm) sudo_ dnf install -y -q "./$pkg" >/dev/null ;;
esac
shot=$(mktemp -d)/smoke.png
rc=0
QT_QPA_PLATFORM=offscreen ARM_GUI_SCREENSHOT="$shot" ARM_GUI_SOURCE="$PWD/tests/audio" \
    timeout 60 arm-gui > smoke.log 2>&1 || rc=$?
cat smoke.log "$shot.txt" 2>/dev/null
echo "arm-gui exited with status $rc"
if [ ! -s "$shot" ] || grep -qiE "module .* is not installed|failed to load|Cannot load" smoke.log \
   || ! grep -qE "selftest: armFound=true armPath=/usr/lib(exec)?/arm-gui/arm files=5" "$shot.txt"; then
    echo "Smoke test FAILED" >&2
    exit 1
fi
echo "Smoke test passed: bundled arm found, 5 files listed"
cp "$shot" "smoke-$kind.png"
