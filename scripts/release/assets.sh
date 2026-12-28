# Sourced with version set. Public verification needs no signing environment.
dmg="Mesa_${version}_universal.dmg"
# mesa for Linux as linux.sh makes it, a file an architecture, kept in LINUX until build.sh signs them.
LINUX=release/linux
linux_x86_64="Mesa_${version}_linux_x86_64.gz" linux_aarch64="Mesa_${version}_linux_aarch64.gz"

linux="$linux_x86_64 $linux_x86_64.sig $linux_aarch64 $linux_aarch64.sig"
assets="$dmg Mesa_universal.dmg Mesa.app.tar.gz Mesa.app.tar.gz.sig $linux install.sh latest.json"

manifest() {
  url="https://github.com/$REPO/releases/download/$tag"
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

check_assets() {
  gh release view "$tag" -R "$REPO" --json isDraft,assets >"$DIST/inventory.json"
  jq -e --argjson draft "$1" --arg expected "$assets SHA256SUMS" '
    .isDraft == $draft and ([.assets[] | select(.state == "uploaded" and .size > 0) | .name] | sort)
      == ($expected | split(" ") | sort)' "$DIST/inventory.json" >/dev/null ||
    { echo "release: unexpected state or incomplete assets for $tag" >&2; exit 1; }
}

check_public() {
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
}
