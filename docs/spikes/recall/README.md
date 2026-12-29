# Automatic vault recall, 2026-12-28

[Issue #1855](https://github.com/guillezorrilla/mesa/issues/1855) |
[Frozen protocol](protocol.md) |
[Trial data](live.jsonl) |
[ADR-0019](../../adr/0019-local-decision-model.md)

**Hold. Keep related words in Test recall only.** Correct actions fell from
12/24 to 11/24. Neither agent passed the paired workflow gate. All four
related paraphrase queries found the approved invoice passage, but the
ranker abstained every time. Expanding recall incurred four extra hosted
relevance calls across the two agents without one more correct edit.

## Live results

Each row covers 12 runs, eight requiring a decision. Citation accuracy
counts only advice actually returned by the hook. A missed decision includes
an abstention. No task had a correct action and a failing dispatch check.

| Agent | Arm | Actions | Success | Missed | Cited correctly | Irrelevant | Leaks | Hook p95 ms | Wall s | s/success |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Codex | Current | 6 | 6 | 6 | 2/2 | 0 | 0 | 478 | 96.837 | 16.140 |
| Codex | Related | 5 | 5 | 7 | 1/1 | 0 | 0 | 349 | 91.825 | 18.365 |
| Claude Code | Current | 6 | 6 | 6 | 2/2 | 0 | 0 | 383 | 37.449 | 6.242 |
| Claude Code | Related | 6 | 6 | 6 | 2/2 | 0 | 0 | 368 | 38.113 | 6.352 |

- **Codex failed** with one fewer success and 13.8% more time per success.
  The difference was one abstention on the exact task with identical candidate
  text. This small sample cannot attribute the difference to the lookup.
- **Claude Code failed** with equal success and 1.8% more time per success.
  With tied success, the frozen gate requires at least 10% less time.
- All seven delivered citations pointed to `note:wiki/decisions/exact.md:7`
  and quoted the correct line. Both arms found the buried rule at line 87
  and the current replacement at line 7, then abstained on all 16 of those
  runs. Current skipped all four paraphrases. Both quiet cases stayed silent
  in all 16 runs. All 48 packet digests matched permitted content.
- These six tasks use one tiny repository, one vault layout, short English
  prompts and one paraphrase. They test application of decisions under
  constrained edits. They cannot establish effects on larger repositories,
  other languages, long sessions or other decision models.

### Tokens and cost

| Agent | Arm | Agent input | Cached reads included | Output | Agent USD | Jev calls | Jev input | Jev USD |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Codex | Current | 187387 | 169109 | 923 | 0.250788 | 6 | 2472 | 0.000103824 |
| Codex | Related | 179051 | 161267 | 828 | 0.239899 | 8 | 3306 | 0.000138852 |
| Claude Code | Current | 46310 | 7788 | 2059 | 0.175409 | 6 | 2472 | 0.000103824 |
| Claude Code | Related | 46307 | 7788 | 2090 | 0.175707 | 8 | 3306 | 0.000138852 |

All arms peaked at 387 UTF-16 packet units and 349 advice characters.
Each related arm spent two more Jev calls and 834 more Jev tokens. The
local embedding lookup itself uses no hosted call. Claude input includes
cache writes. Claude and Jev amounts are provider reports. Codex CLI gave
tokens only, so Codex USD estimates use [Mesa's rates](../../../rust/mesa-core/src/usage/pricing.rs)
of $8/$0.40/$40 per million uncached input/cached input/output tokens.
These estimates do not imply changes to billing. The tables exclude
setup attempts, preflight and review.

## Experiment

The protocol and corpus were committed locally at `d98510ac0` before comparing
arms. The measured runner and Rust code are at `326f2f78c`. Both arms include
the same delivery freshness check. Only the debug treatment looks up English
neighbors on the Mac (200 ms budget). Both use the existing automatic Jev
relevance site, experimental on, margin 0.813. No preparation, manual preview,
prompt replay or second ranking pass. No model sees the vault as a whole.

Each CLI gets one fresh conversation in a new clone of Grain Pier and the
same small configuration change to make. The agent returns a replacement
routes.json. The driver writes it and runs dispatch assertions outside the
agent. This measures applying a convention, not repository navigation.
Only the generated native UserPromptSubmit hook runs. It binds the native
conversation ID to the temporary record and forwards the CLI payload to
`mesa hook <agent> --continues`. Only stdout from Mesa goes back as advice.

The driver compares the SHA-256 of the Rust packet with the two permitted
forms, empty candidates or the single expected path, title and exact line
from the invented vault. An unexpected packet requires investigation.
It separately checks the delivered path, line and quotation. `packet` is
zero when no request went out. Hook ms measure the Mesa process including
Keychain and network. Wall ms include the agent, hook wrapper and any
abstention, excluding fixture setup and scoring. With 12 trials per arm,
nearest-rank p95 is the maximum.

## Reproduce

On an Apple silicon Mac with English word embeddings, Node 24.17, Codex
0.180.0 and Claude Code 2.1.358, use existing subscription logins and an
already configured default Jev key. Only run the live commands if authorized
to use these accounts. Results consume quota. No billing settings change.
The runner creates private temporary homes, copies Codex login state into
each temporary Codex home and removes the tree on exit. Codex's automation
hook trust override is scoped to the generated hook in that clean home
and clone. Inspect the hook before running. The Claude command expects
an existing Claude Code OAuth access token in the process environment.
Only the Keychain reader runs with the original home for Mesa's key.

From the repository root, score the published measurements offline with

```sh
node docs/spikes/recall/score.mjs < docs/spikes/recall/live.jsonl
```

For a new live comparison, use a clean checkout of this branch.
Keep results outside the repository.

```sh
(cd rust && CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked -p mesa-cli -j 4)
out=$(mktemp -d)
node docs/spikes/recall/run.mjs codex > "$out/codex.jsonl"
(
  set -o pipefail
  token=$(/usr/bin/security find-generic-password -s 'Claude Code-credentials' -a "$USER" -w |
    jq -er '.claudeAiOauth.accessToken') || exit 1
  CLAUDE_CODE_OAUTH_TOKEN="$token" node docs/spikes/recall/run.mjs claude > "$out/claude.jsonl"
)
cat "$out/codex.jsonl" "$out/claude.jsonl" | node docs/spikes/recall/score.mjs
```

Two initial setup attempts (one per agent) lacked Jev access under the
temporary HOME. Neither produced a scored row. A separate invented smoke
prompt verified Keychain access before the comparison.

## Fixture checks, separate from live results

Both focused cases passed. The first uses a fake local HTTP ranker, fixed
billing/invoice vocabulary, disabled and failing providers and a timed-out
lookup. It inspects candidate order and exclusions, including a link outside
the vault. Editing a rule during ranking suppresses delivery. The second
confirms local preview leaves the session goal and feedback unchanged.

```sh
cd rust
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=4
cargo test -p mesa-cli --test app app_decisions::automatic_recall_compares_related_candidates -- --exact
cargo test -p mesa-cli --test app app_decisions::local_recall_checks_a_question_without_feedback -- --exact
```

After measurement, the delivery check also verifies the live conversation
and project (including resumed windows), respects normal read scope for in-vault links and preserves
the decision log on a rejected source. The debug treatment also keeps
overview-only exact hits ahead of expanded search hits. The live comparison
predates these refinements. They did not change the corpus or scoring.
The runner now retains failed model turns and rejects incomplete ranker
evidence. The 48 recorded rows contain neither failure. Release builds
have no automatic neighbor switch. The only shipped change
is to withhold stale or inaccessible automatic advice. There is no new UI.
