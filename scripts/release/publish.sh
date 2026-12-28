#!/bin/sh
# Publishes what build.sh made as the GitHub Release v<version> (ADR-0017, docs/release.md): the
# DMG under its versioned and its stable "latest" name, the update archive and its signature,
# mesa for Linux with its signatures and install.sh (ADR-0049), latest.json for both updaters (#429),
# and SHA256SUMS. Only drafts accept uploads. A retry after publication can repair the beta feed.
set -eu
cd "$(dirname "$0")/../.."
test "${GITHUB_ACTIONS:-}" = true
test "$GITHUB_REPOSITORY" = guillezorrilla/mesa
. scripts/release/env.sh

tag="v$version"
test "$TAG" = "$tag"
test "$REPO" = "$GITHUB_REPOSITORY"
sh scripts/release/version.sh --check
linux="$linux_x86_64 $linux_x86_64.sig $linux_aarch64 $linux_aarch64.sig"
# shellcheck disable=SC2086 # one word per asset
for file in "$dmg" Mesa.app.tar.gz Mesa.app.tar.gz.sig $linux; do
  [ -s "$DIST/$file" ] || { echo "release: no $DIST/$file; run pnpm release:build first" >&2; exit 1; }
done
xcrun stapler validate -q "$DIST/$dmg" ||
  { echo "release: $dmg is not notarised; run pnpm release:sign" >&2; exit 1; }
# Check again after the owner approves and the build finishes.
git fetch -q --no-tags origin refs/heads/main:refs/remotes/origin/main
state=$(node scripts/release/prepare.mjs --check)
if [ "$beta" = 1 ]; then
  # Never create a tag as a side effect of publishing.
  test "$(gh release view beta -R "$REPO" --json isPrerelease,isDraft -q '.isPrerelease and (.isDraft | not)')" = true
fi

cp "$DIST/$dmg" "$DIST/Mesa_universal.dmg"
url="https://github.com/$REPO/releases/download/$tag"
manifest() {
  jq -en --arg v "$version" --arg sig "$(cat "$1/Mesa.app.tar.gz.sig")" --arg url "$url/Mesa.app.tar.gz" \
    --arg x_sig "$(cat "$1/$linux_x86_64.sig")" --arg x_url "$url/$linux_x86_64" \
    --arg a_sig "$(cat "$1/$linux_aarch64.sig")" --arg a_url "$url/$linux_aarch64" \
    --arg notes "https://github.com/$REPO/releases/tag/$tag" \
    --arg date "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
    '{version: $v, notes: $notes, pub_date: $date, platforms: {
       "darwin-aarch64": {signature: $sig, url: $url}, "darwin-x86_64": {signature: $sig, url: $url},
       "linux-x86_64": {signature: $x_sig, url: $x_url},
       "linux-aarch64": {signature: $a_sig, url: $a_url}}} | select(all(.platforms[]; .signature | test("\\S")))'
}
manifest "$DIST" >"$DIST/latest.json"
sha256() { shasum -a 256 "$DIST/$1" | cut -d ' ' -f 1; }
sed -e "s/@VERSION@/$version/g" -e "s/@SHA256_X86_64@/$(sha256 "$linux_x86_64")/" \
  -e "s/@SHA256_AARCH64@/$(sha256 "$linux_aarch64")/" scripts/release/install.sh >"$DIST/install.sh"
assets="$dmg Mesa_universal.dmg Mesa.app.tar.gz Mesa.app.tar.gz.sig $linux install.sh latest.json"
# shellcheck disable=SC2086 # one word per asset
(cd "$DIST" && shasum -a 256 $assets >SHA256SUMS)

check_assets() {
  gh release view "$tag" -R "$REPO" --json isDraft,assets >"$DIST/inventory.json"
  jq -e --argjson draft "$1" --arg expected "$assets SHA256SUMS" '
    .isDraft == $draft and ([.assets[] | select(.state == "uploaded" and .size > 0) | .name] | sort)
      == ($expected | split(" ") | sort)' "$DIST/inventory.json" >/dev/null ||
    { echo "release: unexpected state or incomplete assets for $tag" >&2; exit 1; }
}

if [ "$state" != published ]; then
  node scripts/release/notes.mjs "$version" >"$DIST/notes.md"
  if [ "$state" = new ]; then
    gh release create "$tag" -R "$REPO" --verify-tag --draft --target "$GITHUB_SHA" \
      --title "Mesa $version" --notes-file "$DIST/notes.md"
  fi
  state=$(node scripts/release/prepare.mjs --check)
  test "$state" = draft
  # shellcheck disable=SC2086 # one word per asset
  (cd "$DIST" && gh release upload "$tag" -R "$REPO" --clobber $assets SHA256SUMS)
  state=$(node scripts/release/prepare.mjs --check)
  test "$state" = draft
  check_assets true
  if [ "$beta" = 1 ]; then channel="--prerelease --latest=false"; else channel="--prerelease=false --latest"; fi
  # shellcheck disable=SC2086 # two channel flags
  gh release edit "$tag" -R "$REPO" --draft=false $channel --notes-file "$DIST/notes.md"
fi

# A retry must not advertise a public release that lost an asset.
check_assets false
# A rerun signs different bytes. Compare the public feed with the public signatures.
public="$DIST/public"
gh release download "$tag" -R "$REPO" --pattern latest.json --pattern '*.sig' --pattern SHA256SUMS \
  --dir "$public" --clobber
# Check the original archives without downloading the builds again.
jq -e --rawfile sums "$public/SHA256SUMS" '
  [.assets[] | select(.name != "SHA256SUMS")] |
  all(.[]; .digest | test("^sha256:[0-9a-f]{64}$")) and
  (map(.digest[7:] + "  " + .name) | sort) == ($sums | split("\n") | map(select(. != "")) | sort)
' "$DIST/inventory.json" >/dev/null ||
  { echo "release: inconsistent public checksums for $tag" >&2; exit 1; }
manifest "$public" >"$DIST/expected.json"
jq -es 'length == 2 and (.[1].pub_date | fromdateiso8601 | todateiso8601) == .[1].pub_date
  and (.[0] | del(.pub_date)) == (.[1] | del(.pub_date))' \
  "$DIST/expected.json" "$public/latest.json" >/dev/null ||
  { echo "release: invalid public manifest for $tag" >&2; exit 1; }
if [ "$beta" = 1 ]; then
  state=$(node scripts/release/prepare.mjs --check)
  test "$state" = published
  gh release upload beta -R "$REPO" --clobber "$public/latest.json"
else
  test "$(gh api "repos/$REPO/releases/latest" --jq .tag_name)" = "$tag" ||
    { echo "release: $tag is not latest" >&2; exit 1; }
fi
echo "release: published https://github.com/$REPO/releases/tag/$tag"
