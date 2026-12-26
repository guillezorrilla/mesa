#!/bin/sh
# Fails when any tracked text file contains an em dash (U+2014).
# Vendored third-party skills under .agents/skills and .claude/skills are excluded:
# they are managed by the skills CLI and would be overwritten on update.
# So are the four library skills copied unchanged from kepano/obsidian-skills (each
# folder's NOTICE names the commit): they keep upstream punctuation. So does pnpm-lock.yaml,
# generated, where packages' own deprecation notices land. So are the rust ports' recordings
# (packages/*/rust/*/cases.jsonl and test-inputs.jsonl): inputs and outputs as the original
# saw them, which a rewrite would invalidate.
set -eu
cd "$(dirname "$0")/.."
hits=$(git ls-files -z ':!.agents/skills' ':!.claude/skills' ':!skills/obsidian-markdown' \
  ':!skills/obsidian-bases' ':!skills/json-canvas' ':!skills/obsidian-cli' ':!pnpm-lock.yaml' \
  ':!packages/*/rust/*/cases.jsonl' ':!packages/*/rust/*/test-inputs.jsonl' | xargs -0 grep -Il "$(printf '\342\200\224')" 2>/dev/null || true)
if [ -n "$hits" ]; then
  echo "em dash (U+2014) found in:"
  echo "$hits"
  exit 1
fi
echo "no em dashes"
