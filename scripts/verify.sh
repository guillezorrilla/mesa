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
# The app cases of the files named. Half of a case is waiting for a program, so two run for each core.
app_cases() {
  cases=''
  for file in "$@"; do
    case $file in
      app_*)
        grep -q "^mod $file;$" rust/mesa-cli/tests/app.rs || { echo "verify: no app cases $file" >&2; return 1; }
        cases="$cases $file::"
        ;;
      *) cases="$cases $file" ;;
    esac
  done
  # shellcheck disable=SC2086 # a file a word
  RUST_TEST_THREADS=${RUST_TEST_THREADS:-$(($(getconf _NPROCESSORS_ONLN) * 2))} \
    cargo test --quiet --package mesa-cli --test app --manifest-path rust/Cargo.toml -- $cases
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
fi
if run rust-test; then
  # The app cases (rust/mesa-cli/tests, which need tmux) are one program. A part has every nth file
  # of them, by app.rs's list; the first has every other test too.
  part=1/1
  [ "$stage" = all ] || part=${1:-1/1}
  files=$(sed -n 's/^mod \(app_[a-z0-9_]*\);$/\1/p' rust/mesa-cli/tests/app.rs |
    awk -v k="${part%/*}" -v n="${part#*/}" 'NR % n == k % n')
  [ -n "$files" ] || { echo "verify: no tests in part $part" >&2; exit 1; }
  others=0
  case $part in 1/*)
    cargo test --quiet --workspace --exclude mesa-cli --no-fail-fast --manifest-path rust/Cargo.toml || others=$?
    cargo test --quiet --package mesa-cli --bins --manifest-path rust/Cargo.toml || others=$?
    files="$files every_file_of_cases_is_in_this_program common::" ;;
  esac
  # shellcheck disable=SC2086 # a file a word
  app_cases $files
  [ "$others" = 0 ]
fi
# The part of rust-test a pull request runs on a Mac: mesa-core's unit tests and the app cases of what
# depends on macOS. The one list of them, by the parts in ci.yml's MAC_PATHS; to add one, name its file
# in rust/mesa-cli/tests. A name that is no file of cases fails. A case that only passes through one of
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
  cargo test --quiet --manifest-path rust/Cargo.toml --package mesa-core --lib
  app_cases "$@"
fi
if run native; then
  cargo test --quiet --manifest-path apps/desktop/src-tauri/Cargo.toml
  # The push extension's decrypt logic against core's vectors.json (#1016); CryptoKit is Apple's.
  if [ "$(uname)" = Darwin ]; then
    swift test --quiet --package-path apps/mobile/targets/notifications
  fi
fi
echo "verify: $stage green"
