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
# A killed server's pane-died hooks run `mesa hook` in the background; let them write before the wipe.
sleep 0.5
# What a case may change, wiped before each; the home is built once per job and copied after.
state=".mesa .claude .claude.json .codex .gemini vault code Library/LaunchAgents"
for path in $state; do
  # A process an earlier case started may still be writing there: let it settle and retry.
  for try in 1 2 3 4 5; do
    rm -rf "${HOME:?}/$path" 2>/dev/null && break
    sleep 0.5
  done
  [ ! -e "$HOME/$path" ] || rm -rf "${HOME:?}/$path"
done
template="$RUNNER_TEMP/fixture-home"
if [ -d "$template" ]; then
  # A late writer from an earlier case can recreate a folder between the wipe and the copy, and cp
  # then nests the template inside it: copy again until the profile's config is where it belongs.
  for try in 1 2 3 4 5 6 7 8 9 10; do
    for path in $state; do
      [ -e "$template/$path" ] || continue
      rm -rf "${HOME:?}/$path" 2>/dev/null || true
      mkdir -p "$(dirname "$HOME/$path")"
      cp -Rp "$template/$path" "$HOME/$path"
    done
    [ -f "$HOME/.mesa/default/config.yaml" ] && [ ! -e "$HOME/.mesa/.mesa" ] && exit 0
    sleep 0.5
  done
  echo "app-fixture: the profile's config did not settle" >&2
  exit 1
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

# Three receipts of 2026-01-01 for the daily note's cases (invented content): a decision with
# Faro's answers, a vault change naming its note, and an automation run the note leaves out.
receipts="$HOME/vault/receipts/2026/01"
mkdir -p "$receipts"
cat >"$receipts/20260101T093000Z-action-01KDXA0000000000000000000A.md" <<'EOF'
---
created: 2026-01-01T09:30
updated: 2026-01-01T09:30
source: mesa
type: action
kind: decision
id: 01KDXA0000000000000000000A
profile: default
project: lantern-cove
started: 2026-01-01T09:30
status: ok
command: mesa decide
decisions:
  - question: state
    kind: Choice
    answer: idle
    probabilities:
      working: 0.05
      idle: 0.95
    confidence: 0.95
    backend: rules
  - question: human
    kind: Noul
    answer: false
    probabilities: 0.1
    backend: rules
inputs: {}
outputs: {}
---
Chose [[idle]] for the tide session

## Details

None.
EOF
cat >"$receipts/20260101T101500Z-action-01KDXA0000000000000000000B.md" <<'EOF'
---
created: 2026-01-01T10:15
updated: 2026-01-01T10:15
source: mesa
type: action
kind: vault-change
id: 01KDXA0000000000000000000B
profile: default
started: 2026-01-01T10:15:00.000Z
status: ok
command: mesa vault save note --title "Tide tables"
decisions: []
outputs:
  target: wiki/notes/tide tables (draft).md
---
Saved note Tide tables
EOF
cat >"$receipts/20260101T110000Z-action-01KDXA0000000000000000000C.md" <<'EOF'
---
created: 2026-01-01T11:00
updated: 2026-01-01T11:00
source: mesa
type: action
kind: automation
id: 01KDXA0000000000000000000C
profile: default
started: 2026-01-01T11:00
status: ok
command: mesa automations tick
---
Ran the nightly tide check
EOF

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
