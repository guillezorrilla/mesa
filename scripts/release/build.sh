#!/bin/sh
# Builds a release into release/dist (ADR-0017, docs/release.md): the mesa CLI as one universal
# executable (a Node single executable application), the universal Mesa.app with it inside as
# Contents/MacOS/mesa, signed, notarised and stapled by Tauri, its DMG and update archive, and
# then sign.sh notarises and checks the DMG.
#
# APPLE_SIGNING_IDENTITY=- pnpm release:build makes an ad-hoc signed test build with no secrets.
set -eu
cd "$(dirname "$0")/../.."
. scripts/release/env.sh

# Node 26 for the single executable: pinned, and checked against nodejs.org's SHASUMS256.txt.
NODE_VERSION=26.10.0
NODE_SHA256_arm64=751fdf7439f115d87ee2a8f3f18c065b6151852068e3e666ac60ac2996f75ac9
NODE_SHA256_x64=ebbe9ab9b58ad6bb54390d6e2c862c1afa7d4475fb7e8ae8146acde211bf70df
if [ $adhoc = 0 ]; then
  require APPLE_API_KEY APPLE_API_ISSUER TAURI_SIGNING_PRIVATE_KEY TAURI_SIGNING_PRIVATE_KEY_PASSWORD
  api_key_file
  # CI: the certificate goes into a keychain of its own, which the workflow deletes after.
  if [ -n "${GITHUB_ACTIONS:-}" ]; then
    require APPLE_CERTIFICATE APPLE_CERTIFICATE_PASSWORD RUNNER_TEMP
    keychain="$RUNNER_TEMP/mesa-release.keychain-db"
    keychain_password=$(openssl rand -hex 24)
    security create-keychain -p "$keychain_password" "$keychain"
    security set-keychain-settings -lut 21600 "$keychain"
    security unlock-keychain -p "$keychain_password" "$keychain"
    (umask 077 && printf %s "$APPLE_CERTIFICATE" | base64 -d >"$RUNNER_TEMP/mesa-cert.p12")
    security import "$RUNNER_TEMP/mesa-cert.p12" -k "$keychain" -P "$APPLE_CERTIFICATE_PASSWORD" \
      -T /usr/bin/codesign >/dev/null
    rm -f "$RUNNER_TEMP/mesa-cert.p12"
    security set-key-partition-list -S apple-tool:,apple: -s -k "$keychain_password" "$keychain" >/dev/null
    # shellcheck disable=SC2046 # the existing keychains, one word each
    security list-keychains -d user -s "$keychain" $(security list-keychains -d user | tr -d '"')
  fi
  signing_identity
fi

# --- The CLI as one universal executable --------------------------------------------------
work=release/sea
rm -rf "$work" "$DIST"
mkdir -p "$work" "$DIST" release/node
for arch in arm64 x64; do
  dir=release/node/node-v$NODE_VERSION-darwin-$arch
  # Node's LICENSE too, for the attributions (#478).
  if [ ! -x "$dir/bin/node" ] || [ ! -f "$dir/LICENSE" ]; then
    curl -fsSL -o "$dir.tar.gz" "https://nodejs.org/dist/v$NODE_VERSION/node-v$NODE_VERSION-darwin-$arch.tar.gz"
    eval "sum=\$NODE_SHA256_$arch"
    echo "$sum  $dir.tar.gz" | shasum -a 256 -c --quiet
    tar -xzf "$dir.tar.gz" -C release/node "node-v$NODE_VERSION-darwin-$arch/bin/node" \
      "node-v$NODE_VERSION-darwin-$arch/LICENSE"
    rm "$dir.tar.gz"
  fi
done
case $(uname -m) in arm64) node=release/node/node-v$NODE_VERSION-darwin-arm64/bin/node ;;
*) node=release/node/node-v$NODE_VERSION-darwin-x64/bin/node ;; esac

pnpm --filter @mesa/core --filter @mesa/cli build
# One ESM file; CommonJS dependencies reach Node's builtins through a real require.
pnpm --filter @mesa/cli exec esbuild dist/mesa.js --bundle --platform=node --format=esm \
  --target=node26 --outfile="$PWD/$work/mesa.mjs" --log-level=warning \
  --banner:js="import { createRequire as __mesaRequire } from 'node:module'; const require = __mesaRequire(import.meta.url);"
printf %s "$version" >"$work/version"
# The build number only grows: main's history is linear (protect.sh), so its commit count does.
build_number=$(git rev-list --count HEAD)
printf %s "$build_number" >"$work/build"
# Run by the pinned Node, so the Node it attributes is the one the executable is built from.
"$node" scripts/release/licenses.mjs "$work/attributions.json"

# The assets mesa reads inside the executable: the version, the build number, the attributions,
# the changelog (the release notes), the vault template, the skills.
for arch in arm64 x64; do
  # A code cache made by the other arch is rejected, with a warning on every start
  # (docs/spikes/app-efficiency.md): each slice is built by its own arch's Node, x64 under Rosetta
  # on Apple silicon (as the smoke check runs it); an Intel Mac cannot run arm64, so that slice
  # goes without a cache there.
  builder=release/node/node-v$NODE_VERSION-darwin-$arch/bin/node cache=1
  case $(uname -m)-$arch in
  arm64-x64) builder="arch -x86_64 $builder" ;;
  x86_64-arm64) builder=$node cache=0 ;;
  esac
  git ls-files skills | "$node" -e '
    const [work, arch, base, cache] = process.argv.slice(1);
    const files = require("node:fs").readFileSync(0, "utf8").trim().split("\n");
    const assets = { version: `${work}/version`, build: `${work}/build`,
      "attributions.json": `${work}/attributions.json`, "CHANGELOG.md": "CHANGELOG.md", "vault-AGENTS.md": "packages/core/templates/vault-AGENTS.md" };
    for (const file of files) assets[file] = file;
    console.log(JSON.stringify({ main: `${work}/mesa.mjs`, mainFormat: "module", output: `${work}/mesa-${arch}`,
      executable: base, assets, disableExperimentalSEAWarning: true, useCodeCache: cache === "1" }));
  ' "$work" "$arch" "release/node/node-v$NODE_VERSION-darwin-$arch/bin/node" "$cache" >"$work/sea-$arch.json"
  $builder --build-sea "$work/sea-$arch.json" >/dev/null
  codesign --sign - --force "$work/mesa-$arch"
done
# externalBin wants one per target: each slice for its arch's compile, the universal one to ship.
bin=apps/desktop/src-tauri/binaries/mesa
mkdir -p "$(dirname "$bin")"
cp "$work/mesa-arm64" "$bin-aarch64-apple-darwin"
cp "$work/mesa-x64" "$bin-x86_64-apple-darwin"
lipo -create "$work/mesa-arm64" "$work/mesa-x64" -output "$bin-universal-apple-darwin"

# --- The Rust mesa beside it, with MESA_RUST_CLI=1 (rust/CUTOVER.md) -------------------------
# Contents/MacOS/mesa-rs, the binary the cutover names mesa. The app still runs the Node one, and
# mesa-rs has no original to fall back to inside the bundle: it answers what is ported and fails
# on the rest.
rustup target add aarch64-apple-darwin x86_64-apple-darwin >/dev/null
rust_cli=${MESA_RUST_CLI:-0}
case $rust_cli in 0 | 1) ;; *) echo "release: MESA_RUST_CLI is 0 or 1, not $rust_cli" >&2; exit 1 ;; esac
if [ "$rust_cli" = 1 ]; then
  for target in aarch64-apple-darwin x86_64-apple-darwin; do
    # MESA_BUILD makes it a release: `mesa about` gives this build number and its attributions.
    MESA_BUILD=$build_number cargo build --release --locked --quiet --manifest-path rust/app/Cargo.toml --target "$target"
    cp "rust/app/target/$target/release/mesa" "$bin-rs-$target"
  done
  lipo -create "$bin-rs-aarch64-apple-darwin" "$bin-rs-x86_64-apple-darwin" \
    -output "$bin-rs-universal-apple-darwin"
fi

# --- The app, its DMG and its update archive -----------------------------------------------
overrides="\"macOS\":{\"bundleVersion\":\"$build_number\"}"
# An ad-hoc build without the updater key makes no update archive.
[ -n "${TAURI_SIGNING_PRIVATE_KEY:-}" ] || overrides="$overrides,\"createUpdaterArtifacts\":false"
[ "$rust_cli" = 0 ] || overrides="$overrides,\"externalBin\":[\"binaries/mesa\",\"binaries/mesa-rs\"]"
# Tauri would import APPLE_CERTIFICATE into a keychain of its own; the one above is used instead.
(cd apps/desktop && env -u APPLE_CERTIFICATE -u APPLE_CERTIFICATE_PASSWORD \
  pnpm exec tauri build --target universal-apple-darwin --ci \
  --config src-tauri/tauri.release.conf.json \
  --config "{\"bundle\":{$overrides}}")

cp "$BUNDLE/dmg/$dmg" "$DIST/"
[ -z "${TAURI_SIGNING_PRIVATE_KEY:-}" ] ||
  cp "$BUNDLE/macos/Mesa.app.tar.gz" "$BUNDLE/macos/Mesa.app.tar.gz.sig" "$DIST/"

# --- Smoke checks: both slices of the bundled mesa run and report this version --------------
mesa="$BUNDLE/macos/Mesa.app/Contents/MacOS/mesa"
[ "$(lipo -archs "$mesa")" = "x86_64 arm64" ] || { echo "release: $mesa is not universal" >&2; exit 1; }
for arch in arm64 x86_64; do
  got=$(arch -"$arch" "$mesa" --version 2>"$work/smoke-$arch.err")
  [ "$got" = "$version" ] || { echo "release: $arch mesa --version says $got, not $version" >&2; exit 1; }
  # A start must say nothing on stderr: a rejected code cache warns there.
  [ ! -s "$work/smoke-$arch.err" ] || { echo "release: $arch mesa warned: $(cat "$work/smoke-$arch.err")" >&2; exit 1; }
done
if [ "$rust_cli" = 1 ]; then
  rs="$BUNDLE/macos/Mesa.app/Contents/MacOS/mesa-rs"
  [ "$(lipo -archs "$rs")" = "x86_64 arm64" ] || { echo "release: $rs is not universal" >&2; exit 1; }
  for arch in arm64 x86_64; do
    got=$(arch -"$arch" "$rs" --version)
    [ "$got" = "$version" ] || { echo "release: $arch mesa-rs --version says $got, not $version" >&2; exit 1; }
  done
fi
echo "release: built Mesa $version (build $build_number) into $DIST"

[ $adhoc = 1 ] || sh scripts/release/sign.sh
