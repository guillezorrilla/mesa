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
# What a case may change, wiped before each; the home is built once per job and copied after.
state=".mesa .claude .claude.json .codex vault code Library/LaunchAgents"
for path in $state; do rm -rf "${HOME:?}/$path"; done
template="$RUNNER_TEMP/fixture-home"
if [ -d "$template" ]; then
  for path in $state; do
    [ -e "$template/$path" ] || continue
    mkdir -p "$(dirname "$HOME/$path")"
    cp -Rp "$template/$path" "$HOME/$path"
  done
  exit 0
fi
# Fixed dates make the projects' commits, and so their hashes, the same on every runner.
export GIT_AUTHOR_DATE=2026-01-01T00:00:00Z GIT_COMMITTER_DATE=2026-01-01T00:00:00Z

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

# Task graphs, one gate open and one resolved, for the tasks and gates cases (invented content; one
# task's keys out of the schema's order, one waiting task whose state the deps decide).
cat >"$HOME/.mesa/default/tasks.json" <<'EOF'
{
  "tasks": [
    {"id": "t-tide0001", "spec": "Parse the tide tables into JSON\nWith tests.", "graph": "tides", "deps": [], "state": "succeeded", "coordinator": "a1b2c3d4", "createdAt": "2026-11-01T09:00:00.000Z", "startedAt": "2026-11-01T09:01:00.000Z", "worker": "b2c3d4e5"},
    {"id": "t-tide0002", "spec": "Draw the tide chart", "graph": "tides", "deps": ["t-tide0001"], "state": "pending", "coordinator": "a1b2c3d4", "createdAt": "2026-11-01T09:02:00.000Z"},
    {"state": "ready", "deps": ["t-tide0002"], "id": "t-tide0003", "graph": "tides", "spec": "  Label the chart's axes", "createdAt": "2026-11-01T09:03:00.000Z"},
    {"id": "t-tide0004", "spec": "Pick the height unit", "graph": "charts", "deps": [], "state": "ready", "coordinator": "a1b2c3d4", "createdAt": "2026-11-01T09:04:00.000Z"},
    {"id": "t-tide0005", "spec": "Port the old parser", "graph": "charts", "deps": [], "state": "failed", "worker": "c3d4e5f6", "reason": "ended without a report", "startFailures": 1, "createdAt": "2026-11-01T09:05:00.000Z"}
  ],
  "gates": [
    {"id": "g-tide0001", "task": "t-tide0004", "question": "Store tide heights in metres or feet?", "options": ["metres", "feet"], "by": "a1b2c3d4", "at": "2026-11-01T09:06:00.000Z"},
    {"id": "g-tide0002", "task": "t-tide0001", "question": "CSV or JSON?", "options": ["csv", "json"], "at": "2026-11-01T09:07:00.000Z", "option": "json", "resolvedAt": "2026-11-01T09:08:00.000Z"}
  ]
}
EOF

mkdir -p "$template"
for path in $state; do
  [ -e "$HOME/$path" ] || continue
  mkdir -p "$(dirname "$template/$path")"
  cp -Rp "$HOME/$path" "$template/$path"
done
