#!/bin/sh
# The merge gate. `pnpm verify` runs every stage; .github/workflows/ci.yml runs each stage as its
# own job in parallel (`pnpm verify <stage> [vitest args]`), and its `verify` job needs them all.
# Linux runs rust-test as rust-unit and four parts of rust-app. The nightly Mac runs it whole.
# `rust-mac` is a part of rust-test, for its `native` job alone.
set -eu
cd "$(dirname "$0")/.."
stage=${1:-all}
case $stage in all | checks | test | mobile | rust-lint | rust-test | rust-unit | rust-app | rust-mac | native | desktop | swift) ;; *) echo "usage: pnpm verify [checks|test|mobile|rust-lint|rust-test|rust-unit|rust-app|rust-mac|native|desktop|swift] [vitest args]" >&2; exit 2 ;; esac
[ $# -gt 0 ] && shift
run() { [ "$stage" = all ] || [ "$stage" = "$1" ]; }
registered() {
  case "$modules" in
    *" $1 "*) ;;
    *) echo "verify: $1 is not in rust/mesa-cli/tests/app.rs" >&2; exit 1 ;;
  esac
}
# Half of a case is waiting for a program, so two run for each core.
app_cases() {
  RUST_TEST_THREADS=${RUST_TEST_THREADS:-$(($(getconf _NPROCESSORS_ONLN) * 2))} \
    cargo test --quiet --package mesa-cli --test app --manifest-path rust/Cargo.toml -- "$@"
}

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
  # The documented recipe for a person's own CI, as written, with the mesa built above (ADR-0064).
  sh docs/examples/api-ci/run.sh "$PWD/rust/target/release/mesa"
fi
part=1/1
case $stage in
  rust-test) part=${1:-1/1} ;;
  rust-app) part=${1:?expected a part like 1/4} ;;
esac
others=0
if run rust-unit || { [ "$stage" = rust-test ] && [ "${part%%/*}" = 1 ]; }; then
  cargo test --quiet --workspace --exclude mesa-cli --no-fail-fast --manifest-path rust/Cargo.toml || others=$?
  cargo test --quiet --package mesa-cli --bins --manifest-path rust/Cargo.toml || others=$?
fi
if run rust-test || run rust-app || run rust-mac; then
  modules=" $(sed -n 's/^mod \(.*\);$/\1/p' rust/mesa-cli/tests/app.rs | tr '\n' ' ')"
fi
if run rust-test || run rust-app; then
  # An unregistered file would be absent from libtest's list.
  for path in rust/mesa-cli/tests/*.rs; do
    file=${path##*/}
    [ "$file" = app.rs ] || registered "${file%.rs}"
  done
  if [ "$part" != 1/1 ]; then
    # Spread each expensive family across runners. An exact name includes nested tests just once.
    listed=$(app_cases --list)
    cases=$(printf '%s\n' "$listed" | awk -v part="$part" '
      BEGIN {
        split(part, p, "/")
        if (part !~ /^[1-9][0-9]*\/[1-9][0-9]*$/ || p[1]+0 > p[2]+0) exit 1
      }
      !sub(/: test$/, "") || NF != 1 { exit 1 }
      (NR-1) % p[2] == p[1]-1')
    [ -n "$cases" ] || { echo "verify: no tests in part $part" >&2; exit 1; }
    # shellcheck disable=SC2086 # one Rust test name per word
    app_cases --exact $cases
  else
    app_cases
  fi
fi
[ "$others" = 0 ]
# Mac-specific Rust checks before the nightly repeat. Add the paths to mac-changed in ci.yml
# and the app modules here. Linux and the nightly Mac run every case.
if [ "$stage" = rust-mac ]; then
  set -- app_bot_suggest app_merge app_decisions app_keys app_audit_sink app_share_own app_slack \
    app_automations app_awake app_phone app_slack_listen \
    app_doctor app_interrupt app_run app_stop app_usage \
    app_sign_in app_sign_in_lock \
    app_managed app_managed_agents app_managed_egress app_managed_share app_library_managed app_profile_move_managed \
    app_about app_installs app_update app_whats_new \
    app_open app_panel app_ports app_resize app_send app_serve app_sessions app_type app_view app_windows
  echo "rust-mac: mesa-core and $*"
  others=0
  cargo test --quiet --manifest-path rust/Cargo.toml --package mesa-core --lib || others=$?
  cases=''
  for file in "$@"; do
    registered "$file"
    cases="$cases $file::"
  done
  # shellcheck disable=SC2086 # a module a word
  app_cases $cases
  [ "$others" = 0 ]
fi
if run native || [ "$stage" = desktop ]; then
  cargo test --quiet --manifest-path apps/desktop/src-tauri/Cargo.toml
fi
if run native || [ "$stage" = swift ]; then
  # The push extension's decrypt logic against core's vectors.json (#1016); CryptoKit is Apple's.
  if [ "$(uname)" = Darwin ]; then
    swift test --quiet --package-path apps/mobile/targets/notifications
  fi
fi
echo "verify: $stage green"
