#!/bin/sh
# The merge gate. `pnpm verify` runs every stage; .github/workflows/ci.yml runs each stage as its
# own job in parallel (`pnpm verify <stage> [vitest args]`), and its `verify` job needs them all.
set -eu
cd "$(dirname "$0")/.."
stage=${1:-all}
case $stage in all | checks | test | mobile | rust-lint | rust-test | native) ;; *) echo "usage: pnpm verify [checks|test|mobile|rust-lint|rust-test|native] [vitest args]" >&2; exit 2 ;; esac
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
# The Rust mesa (ADR-0035) and its crates, one workspace (ADR-0036).
if run rust-lint; then
  cargo fmt --all --check --manifest-path rust/Cargo.toml
  cargo clippy --quiet --workspace --all-targets --manifest-path rust/Cargo.toml -- -D warnings
  # What a test may set is no way round the managed config in a release build (ADR-0042). Not
  # optimised, as only what is compiled in counts.
  CARGO_PROFILE_RELEASE_OPT_LEVEL=0 CARGO_PROFILE_RELEASE_LTO=off \
    cargo build --quiet --release --package mesa-cli --manifest-path rust/Cargo.toml
  sh scripts/release/no-test-names.sh rust/target/release/mesa
fi
if run rust-test; then
  # The app cases (rust/mesa-cli/tests, which need tmux) and each ported crate's recorded cases
  # (tests/cases.rs).
  cargo test --quiet --workspace --no-fail-fast --manifest-path rust/Cargo.toml
fi
if run native; then
  cargo test --quiet --manifest-path apps/desktop/src-tauri/Cargo.toml
  # The push extension's decrypt logic against core's vectors.json (#1016); CryptoKit is Apple's.
  if [ "$(uname)" = Darwin ]; then
    swift test --quiet --package-path apps/mobile/targets/notifications
  fi
fi
echo "verify: $stage green"
