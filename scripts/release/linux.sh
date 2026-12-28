#!/bin/sh
# Builds mesa for the Linux machine this runs on into release/linux (ADR-0049, docs/release.md), as
# .github/workflows/linux-build.yml does on Ubuntu 22.04, whose glibc is then the oldest it runs on.
# build.sh signs the files on the Mac that makes the release. They carry no sign-in client of Mesa's,
# as no company rules are read on Linux.
set -eu
cd "$(dirname "$0")/../.."
[ "$(uname -s)" = Linux ] || { echo "release: this builds on Linux; run the workflow Linux build" >&2; exit 1; }

arch=$(uname -m)
# version.sh needs Node, which this machine has not.
version=$(sed -n 's/^  "version": "\(.*\)",$/\1/p' apps/desktop/package.json)
build_number=$(sh scripts/release/build-number.sh)
MESA_BUILD=$build_number \
  cargo build --release --locked --quiet --manifest-path rust/mesa-cli/Cargo.toml
mesa=rust/target/release/mesa
sh scripts/release/no-test-names.sh "$mesa"
got=$("$mesa" --version 2>&1)
[ "$got" = "$version" ] || { echo "release: $arch mesa --version says $got, not $version" >&2; exit 1; }

mkdir -p release/linux
file="release/linux/Mesa_${version}_linux_$arch.gz"
gzip -9n <"$mesa" >"$file"
echo "release: $file, mesa $got on $arch with $(getconf GNU_LIBC_VERSION)"
