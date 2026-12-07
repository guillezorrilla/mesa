#!/bin/sh
# Before each recorded `mesa` case (ADR-0034): an invented home with one profile, its vault and two
# registered git projects. It wipes Mesa's and the agents' state under $HOME, so it refuses to run
# anywhere but the throwaway runner of .github/workflows/rust-app-record.yml.
set -e
if [ "$GITHUB_ACTIONS" != true ] || [ -z "$RUNNER_TEMP" ]; then
  echo "app-fixture: runs only in the rust-app-record workflow" >&2
  exit 1
fi
case "$HOME" in "$RUNNER_TEMP"/*) ;; *) echo "app-fixture: HOME must be under RUNNER_TEMP" >&2; exit 1 ;; esac

for socket in "$TMUX_TMPDIR"/tmux-*/*; do
  [ -S "$socket" ] && tmux -S "$socket" kill-server 2>/dev/null || true
done
rm -rf "$HOME/.mesa" "$HOME/.claude" "$HOME/.claude.json" "$HOME/.codex" "$HOME/vault" "$HOME/code" \
  "$HOME/Library/LaunchAgents"

mesa() {
  out=$(node "$MESA_REPO/packages/cli/dist/mesa.js" "$@" 2>&1) || {
    echo "app-fixture: mesa $* failed: $out" >&2
    ls -la "$HOME" "$HOME/.mesa" >&2 2>&1 || true
    exit 3
  }
}
mesa init --vault "$HOME/vault" --json
for project in lantern-cove my-app; do
  dir="$HOME/code/$project"
  mkdir -p "$dir"
  git -C "$dir" init -q -b main
  printf '# %s\n' "$project" >"$dir/README.md"
  git -C "$dir" add README.md
  git -C "$dir" -c user.name=Fixture -c user.email=fixture@example.com commit -qm init
  mesa register "$dir" --create --json
done
