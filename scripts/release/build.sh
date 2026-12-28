#!/bin/sh
# Builds a release into release/dist (ADR-0017, docs/release.md): the Rust mesa (rust/mesa-cli) as one
# universal executable, the universal Mesa.app with it inside as Contents/MacOS/mesa (ADR-0035),
# signed, notarised and stapled by Tauri, its DMG and update archive, and then sign.sh notarises
# and checks the DMG.
#
# APPLE_SIGNING_IDENTITY=- pnpm release:build makes an ad-hoc signed test build with no secrets.
set -eu
cd "$(dirname "$0")/../.."
. scripts/release/env.sh

# Mesa's own clients for company sign-in (ADR-0046) go to the compile of `mesa` and to nothing else
# that runs here, and into no test build.
google_id=${MESA_GOOGLE_CLIENT_ID:-} google_secret=${MESA_GOOGLE_CLIENT_SECRET:-}
microsoft_id=${MESA_MICROSOFT_CLIENT_ID:-}
unset MESA_GOOGLE_CLIENT_ID MESA_GOOGLE_CLIENT_SECRET MESA_MICROSOFT_CLIENT_ID
[ $adhoc = 0 ] || google_id='' google_secret='' microsoft_id=''
if [ "${google_id:+set}" != "${google_secret:+set}" ]; then
  echo "release: set both MESA_GOOGLE_CLIENT_ID and MESA_GOOGLE_CLIENT_SECRET, or neither (docs/release.md)" >&2
  exit 1
fi
[ -n "$google_id" ] ||
  echo "release: no Google client of Mesa's: sign-in with Google needs a company's own client" >&2

if [ $adhoc = 0 ]; then
  for file in "$linux_x86_64" "$linux_aarch64"; do
    [ -f "$LINUX/$file" ] ||
      { echo "release: no $LINUX/$file; the workflow Linux build makes it (docs/release.md)" >&2; exit 1; }
  done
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

# --- The Rust mesa as one universal executable, Contents/MacOS/mesa (ADR-0035) ------------------
work=release/work
rm -rf "$work" "$DIST"
mkdir -p "$work" "$DIST"
# The build number only grows: main's history is linear (protect.sh), so its commit count does.
build_number=$(git rev-list --count HEAD)
# externalBin wants one per target: each slice for its arch's compile, the universal one to ship.
bin=apps/desktop/src-tauri/binaries/mesa
mkdir -p "$(dirname "$bin")"
rustup target add aarch64-apple-darwin x86_64-apple-darwin >/dev/null
# The app's own attributions (its frontend's npm packages, its shell's crates), which build.rs
# embeds beside the crates mesa links and the skills it ships.
node scripts/release/licenses.mjs "$work/app-attributions.json"
for target in aarch64-apple-darwin x86_64-apple-darwin; do
  # MESA_BUILD makes it a release: `mesa about` gives this build number and its attributions.
  built=0
  MESA_BUILD=$build_number MESA_APP_ATTRIBUTIONS="$PWD/$work/app-attributions.json" \
    MESA_GOOGLE_CLIENT_ID=$google_id MESA_GOOGLE_CLIENT_SECRET=$google_secret \
    MESA_MICROSOFT_CLIENT_ID=$microsoft_id \
    cargo build --release --locked --quiet --manifest-path rust/mesa-cli/Cargo.toml --target "$target" \
    >"$work/cargo.log" 2>&1 || built=$?
  # The secret is in the binary and in no log. The pattern goes on stdin, as argv is for all to see.
  if [ -n "$google_secret" ] && printf %s "$google_secret" | grep -q -F -f - "$work/cargo.log"; then
    rm -f "$work/cargo.log"
    echo "release: cargo printed the Google client's secret, so its output is not shown" >&2
    exit 1
  fi
  cat "$work/cargo.log" >&2
  [ $built = 0 ] || exit $built
  if [ -n "$google_id" ] && ! printf %s "$google_id" | grep -q -a -F -f - "rust/target/$target/release/mesa"; then
    echo "release: the $target mesa has no Google client in it" >&2
    exit 1
  fi
  cp "rust/target/$target/release/mesa" "$bin-$target"
done
lipo -create "$bin-aarch64-apple-darwin" "$bin-x86_64-apple-darwin" -output "$bin-universal-apple-darwin"

# --- The app, its DMG and its update archive -----------------------------------------------
overrides="\"macOS\":{\"bundleVersion\":\"$build_number\"}"
# An ad-hoc build without the updater key makes no update archive.
[ -n "${TAURI_SIGNING_PRIVATE_KEY:-}" ] || overrides="$overrides,\"createUpdaterArtifacts\":false"
# CI already compiled and verified the desktop executable for this commit.
command=build
[ "${1:-}" != --prebuilt-desktop ] || command=bundle
# Tauri would import APPLE_CERTIFICATE into a keychain of its own; the one above is used instead.
(cd apps/desktop && env -u APPLE_CERTIFICATE -u APPLE_CERTIFICATE_PASSWORD \
  pnpm exec tauri "$command" --target universal-apple-darwin --ci \
  --config src-tauri/tauri.release.conf.json \
  --config "{\"bundle\":{$overrides}}")

cp "$BUNDLE/dmg/$dmg" "$DIST/"
[ -z "${TAURI_SIGNING_PRIVATE_KEY:-}" ] ||
  cp "$BUNDLE/macos/Mesa.app.tar.gz" "$BUNDLE/macos/Mesa.app.tar.gz.sig" "$DIST/"

# --- mesa for Linux, signed for `mesa update` as this version ------------------------------
if [ $adhoc = 0 ]; then
  for file in "$linux_x86_64" "$linux_aarch64"; do
    cp "$LINUX/$file" "$DIST/"
    pnpm --dir apps/desktop exec tauri signer sign --app-version "$version" "$PWD/$DIST/$file" >/dev/null
    [ -s "$DIST/$file.sig" ] || { echo "release: $file was not signed" >&2; exit 1; }
  done
fi

# --- Smoke checks: the bundled mesa's slices run and report this version --------------------
mesa="$BUNDLE/macos/Mesa.app/Contents/MacOS/mesa"
[ "$(lipo -archs "$mesa")" = "x86_64 arm64" ] || { echo "release: $mesa is not universal" >&2; exit 1; }
sh scripts/release/no-test-names.sh "$mesa"
# The x86_64 slice runs under Rosetta, and on a person's Mac that makes macOS warn that "Mesa"
# will not open in its next major release; CI's runner checks it, a local build only arm64.
arches=arm64
[ -z "${CI:-}" ] || arches="arm64 x86_64"
for arch in $arches; do
  got=$(arch -"$arch" "$mesa" --version 2>"$work/smoke-$arch.err")
  [ "$got" = "$version" ] || { echo "release: $arch mesa --version says $got, not $version" >&2; exit 1; }
  # A start must say nothing on stderr.
  [ ! -s "$work/smoke-$arch.err" ] || { echo "release: $arch mesa warned: $(cat "$work/smoke-$arch.err")" >&2; exit 1; }
done
echo "release: built Mesa $version (build $build_number) into $DIST"

[ $adhoc = 1 ] || sh scripts/release/sign.sh
