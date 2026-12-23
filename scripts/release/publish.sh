#!/bin/sh
# Publishes what build.sh made as the GitHub Release v<version> (ADR-0017, docs/release.md): the
# DMG under its versioned and its stable "latest" name, the update archive and its signature,
# mesa for Linux with its signatures and install.sh (ADR-0049), latest.json for both updaters (#429),
# and SHA256SUMS. Its notes are the version's CHANGELOG.md
# section (scripts/release/notes.mjs), else GitHub's generated notes. A beta is a prerelease and
# also replaces latest.json on the fixed prerelease `beta`, the beta channel's feed. Re-running
# replaces assets.
set -eu
cd "$(dirname "$0")/../.."
. scripts/release/env.sh

tag="v$version"
linux="$linux_x86_64 $linux_x86_64.sig $linux_aarch64 $linux_aarch64.sig"
# shellcheck disable=SC2086 # one word per asset
for file in "$dmg" Mesa.app.tar.gz Mesa.app.tar.gz.sig $linux; do
  [ -f "$DIST/$file" ] || { echo "release: no $DIST/$file; run pnpm release:build first" >&2; exit 1; }
done
xcrun stapler validate -q "$DIST/$dmg" ||
  { echo "release: $dmg is not notarised; run pnpm release:sign" >&2; exit 1; }
# A release is cut from main only: the tag CI was pushed, or the commit main is at.
git fetch -q origin main
git merge-base --is-ancestor HEAD origin/main ||
  { echo "release: $(git rev-parse --short HEAD) is not on origin/main" >&2; exit 1; }

cp "$DIST/$dmg" "$DIST/Mesa_universal.dmg"
url="https://github.com/$REPO/releases/download/$tag"
jq -n --arg v "$version" --arg sig "$(cat "$DIST/Mesa.app.tar.gz.sig")" --arg url "$url/Mesa.app.tar.gz" \
  --arg x_sig "$(cat "$DIST/$linux_x86_64.sig")" --arg x_url "$url/$linux_x86_64" \
  --arg a_sig "$(cat "$DIST/$linux_aarch64.sig")" --arg a_url "$url/$linux_aarch64" \
  --arg notes "https://github.com/$REPO/releases/tag/$tag" \
  --arg date "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
  '{version: $v, notes: $notes, pub_date: $date, platforms: {
     "darwin-aarch64": {signature: $sig, url: $url}, "darwin-x86_64": {signature: $sig, url: $url},
     "linux-x86_64": {signature: $x_sig, url: $x_url},
     "linux-aarch64": {signature: $a_sig, url: $a_url}}}' \
  >"$DIST/latest.json"
sha256() { shasum -a 256 "$DIST/$1" | cut -d ' ' -f 1; }
sed -e "s/@VERSION@/$version/g" -e "s/@SHA256_X86_64@/$(sha256 "$linux_x86_64")/" \
  -e "s/@SHA256_AARCH64@/$(sha256 "$linux_aarch64")/" scripts/release/install.sh >"$DIST/install.sh"
assets="$dmg Mesa_universal.dmg Mesa.app.tar.gz Mesa.app.tar.gz.sig $linux install.sh latest.json"
# shellcheck disable=SC2086 # one word per asset
(cd "$DIST" && shasum -a 256 $assets >SHA256SUMS)

if gh release view "$tag" -R "$REPO" >/dev/null 2>&1; then
  echo "release: $tag exists; replacing its assets"
else
  if [ $beta = 1 ]; then channel="--prerelease --latest=false"; else channel="--latest"; fi
  node scripts/release/notes.mjs "$version" --published >"$DIST/notes.md"
  if [ -s "$DIST/notes.md" ]; then notes="--notes-file $DIST/notes.md"; else notes=--generate-notes; fi
  # shellcheck disable=SC2086 # the channel and notes flags
  gh release create "$tag" -R "$REPO" --target "$(git rev-parse HEAD)" --title "Mesa $version" \
    $notes $channel
fi
# shellcheck disable=SC2086 # one word per asset
(cd "$DIST" && gh release upload "$tag" -R "$REPO" --clobber $assets SHA256SUMS)

if [ $beta = 1 ]; then
  gh release view beta -R "$REPO" >/dev/null 2>&1 ||
    gh release create beta -R "$REPO" --target main --prerelease --latest=false \
      --title "Beta channel" --notes "The beta update channel's latest.json; the builds are the v*-beta.* releases."
  gh release upload beta -R "$REPO" --clobber "$DIST/latest.json"
fi
echo "release: published https://github.com/$REPO/releases/tag/$tag"
