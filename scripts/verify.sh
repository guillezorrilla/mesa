#!/bin/sh
# The merge gate. `pnpm verify` runs every stage; .github/workflows/ci.yml runs each stage as its
# own job in parallel (`pnpm verify <stage> [vitest args]`), and its `verify` job needs them all.
# `rust-test 2/4` is the second of four parts of rust-test, for as many jobs.
# `rust-mac` is a part of rust-test, for its `native` job alone.
set -eu
cd "$(dirname "$0")/.."
stage=${1:-all}
case $stage in all | checks | test | mobile | rust-lint | rust-test | rust-mac | native) ;; *) echo "usage: pnpm verify [checks|test|mobile|rust-lint|rust-test|rust-mac|native] [vitest args]" >&2; exit 2 ;; esac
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
  # What a test may set is no way round the managed config in a release build (ADR-0043). Not
  # optimised, as only what is compiled in counts.
  CARGO_PROFILE_RELEASE_OPT_LEVEL=0 CARGO_PROFILE_RELEASE_LTO=off \
    cargo build --quiet --release --package mesa-cli --manifest-path rust/Cargo.toml
  sh scripts/release/no-test-names.sh rust/target/release/mesa
fi
if run rust-test; then
  # The app cases (rust/mesa-cli/tests, which need tmux) and each ported crate's recorded cases
  # (tests/cases.rs). A part has every nth test file, by name; the first has the unit and doc tests too.
  part=''
  [ "$stage" = all ] || part=${1:-}
  files=''
  if [ -n "$part" ]; then
    files=$(cargo metadata --no-deps --format-version 1 --manifest-path rust/Cargo.toml |
      jq -r '.packages[].targets[] | select(.kind == ["test"]) | .name' | LC_ALL=C sort -u |
      awk -v k="${part%/*}" -v n="${part#*/}" 'NR % n == k % n { print "--test", $0 }')
    [ -n "$files" ] || { echo "verify: no tests in part $part" >&2; exit 1; }
    case $part in 1/*) files="--lib --bins $files" ;; esac
  fi
  # shellcheck disable=SC2086 # a flag a name
  cargo test --quiet --workspace --no-fail-fast --manifest-path rust/Cargo.toml $files
  case $part in 1/*) cargo test --quiet --workspace --doc --manifest-path rust/Cargo.toml ;; esac
fi
# The part of rust-test a pull request runs on a Mac: mesa-core's unit tests and the app cases of what
# depends on macOS. The one list of them, by the parts in ci.yml's MAC_PATHS; to add one, name its file
# in rust/mesa-cli/tests. Cargo fails on a name that is no test. A case that only passes through one of
# those parts stays out: Linux runs it, and main runs it on a Mac.
if [ "$stage" = rust-mac ]; then
  set -- app_keys app_audit_sink app_share_own app_slack \
    app_automations app_awake app_phone app_slack_listen \
    app_doctor app_interrupt app_run app_stop app_usage \
    app_sign_in app_sign_in_lock \
    app_managed app_managed_agents app_managed_egress app_managed_share app_library_managed app_profile_move_managed \
    app_about app_installs app_update app_whats_new \
    app_open app_panel app_ports app_resize app_send app_sessions app_type app_view app_windows
  echo "rust-mac: mesa-core and $*"
  # shellcheck disable=SC2046 # a flag a name
  cargo test --quiet --no-fail-fast --manifest-path rust/Cargo.toml --package mesa-core --package mesa-cli \
    --lib $(printf -- '--test %s ' "$@")
fi
if run native; then
  cargo test --quiet --manifest-path apps/desktop/src-tauri/Cargo.toml
  # The push extension's decrypt logic against core's vectors.json (#1016); CryptoKit is Apple's.
  if [ "$(uname)" = Darwin ]; then
    swift test --quiet --package-path apps/mobile/targets/notifications
  fi
fi
echo "verify: $stage green"
