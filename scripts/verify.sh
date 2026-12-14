#!/bin/sh
# The merge gate. `pnpm verify` runs every stage; .github/workflows/ci.yml runs each stage as its
# own job in parallel (`pnpm verify <stage> [vitest args]`), and its `verify` job needs them all.
set -eu
cd "$(dirname "$0")/.."
stage=${1:-all}
case $stage in all | checks | test | mobile | native) ;; *) echo "usage: pnpm verify [checks|test|mobile|native] [vitest args]" >&2; exit 2 ;; esac
[ $# -gt 0 ] && shift
run() { [ "$stage" = all ] || [ "$stage" = "$1" ]; }

if run checks; then
  pnpm lint
  pnpm check:version
  # Built first: typecheck reads core's declarations.
  pnpm build
  pnpm typecheck
fi
if run test; then
  # Some tests run core's build; `checks` made it when every stage runs.
  [ "$stage" = all ] || pnpm --filter @mesa/core build
  pnpm test "$@"
fi
if run mobile; then
  # The phone app's dependencies and config against its Expo SDK (ADR-0027).
  pnpm --filter @mesa/mobile doctor
fi
if run native; then
  cargo test --quiet --manifest-path apps/desktop/src-tauri/Cargo.toml
  # The Rust mesa (ADR-0035), its app cases (rust/app/tests) among its tests; they need tmux.
  cargo fmt --check --manifest-path rust/app/Cargo.toml
  cargo clippy --quiet --all-targets --manifest-path rust/app/Cargo.toml -- -D warnings
  cargo test --quiet --no-fail-fast --manifest-path rust/app/Cargo.toml
  # The Rust ports against their recordings (ADR-0034); no held-out inputs, so a run repeats.
  command -v rust-anything >/dev/null || {
    echo "verify: needs rust-anything 5.2.0: cargo install rust-anything --locked --version 5.2.0" >&2
    exit 1
  }
  cargo test --quiet --manifest-path packages/core/rust/js-json/Cargo.toml
  for unit in packages/*/rust/*/rust-anything.json rust/cli-help/rust-anything.json; do
    crate=$(dirname "$unit")
    dir=$(dirname "$(dirname "$crate")")
    if [ "$(basename "$crate")" = html-markdown ]; then
      # Owner-approved exception: its TypeScript is a 34-line wrapper over the Defuddle library, so
      # gate's size limit (200x the original) cannot fit the Defuddle port; its cases still must match.
      (cd "$dir" && rust-anything build rust/html-markdown && rust-anything diff rust/html-markdown)
    else
      (cd "$dir" && rust-anything gate "rust/$(basename "$crate")" --held-out-cases 0)
    fi
  done
  # The push extension's decrypt logic against core's vectors.json (#1016); CryptoKit is Apple's.
  if [ "$(uname)" = Darwin ]; then
    swift test --quiet --package-path apps/mobile/targets/notifications
  fi
fi
echo "verify: $stage green"
