# Sourced by .github/workflows/rust-app-record.yml before recording or replaying `mesa`: an
# invented HOME on the throwaway runner, no Mesa session, and Node's HTTP through the effect sink.
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
export PATH="$CARGO_HOME/bin:$PATH" MESA_REPO="$GITHUB_WORKSPACE"
export TMUX_TMPDIR="$RUNNER_TEMP/tmux" NODE_USE_ENV_PROXY=1 NO_COLOR=1
export HOME="$RUNNER_TEMP/home"
unset MESA_SESSION_ID MESA_PROFILE TMUX
mkdir -p "$HOME" "$TMUX_TMPDIR"
