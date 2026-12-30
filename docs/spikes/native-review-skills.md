# Native review and skill audit, 2026-12-26

## What the installed agents support

Checked the installed versions, command help and vendor references. Only Codex was used to review code.

| Agent | Evidence | Consequence |
| --- | --- | --- |
| Codex CLI 0.180.0 | [Interactive review](https://developers.openai.com/codex/cli/features/), `codex review --help`, `codex exec review --help`. Pairing `--base` and a prompt failed argument parsing. | Prefer `/review`. Mesa Chat maps the bare command to uncommitted changes (`agents/codex/mod.rs`). Without a picker use the native CLI with one target. Keep the Mesa session ID for command restrictions. Isolate the read-only child from nested hook events (ADR-0010) only where permitted. |
| Claude Code 2.1.358 | [Local review](https://code.claude.com/docs/en/code-review-local) and [name collisions](https://code.claude.com/docs/en/skills#resolve-skills-that-share-a-name). The project takes the bundled skill's name. `claude ultrareview --help` describes a cloud run. | Use the bundled `/review` alias only when available and unambiguous. Use an explicit target because the default can skip pushed commits. |
| Antigravity CLI 1.6.4 | `agy help review` and `agy help code-review` both returned unknown subcommand. The [CLI reference](https://antigravity.google/docs/cli/reference/) lists a diff viewer. Google's [code-review example](https://antigravity.google/docs/skills) is a custom skill. | No verified native reviewer. The project skill can give advisory findings in the agy session while marking the native check incomplete. |

The review session goal selects a project's own skill when present (ADR-0024). The Mesa repository keeps its entry point because native findings alone do not establish compliance with every issue criterion and repo standard. The wrapper leaves the review method to the agent. A prompt instructs the agent to stop on failure. It cannot enforce this in the provider.

## Skill inventory

Codex audited the tracked sources against their callers for obsolete model directions, conflicting rules, repeated work and unique output or permission requirements. [Doctor prompt-audit](https://code.claude.com/docs/en/commands) is a Claude Code skill. Codex doctor provides installation diagnostics. No Claude run, external council or installed skill changes were needed.

| Scope | Decision | What still needs the skill |
| --- | --- | --- |
| Project `code-review` (`project-review` since 2026-12-30, so Claude Code's own `code-review` is reachable) | Replace implementation | Remove the parallel reviewer prompts, smell catalogue and model selection. Keep scope, failures, Standards and Spec. Explicit Codex invocation prevents automatic selection inside review. |
| Project `verifier-app` | Keep | The desktop harness distinguishes real bridge calls from fakes. |
| `mesa` | Revise | Session delivery, worker reporting, bot and advisor rules are specific to Mesa. Drop the fixed model recipe and repeated coordination advice. Keep permission instructions consistent with ADR-0003. |
| `agent-guidelines` | Revise | Keep live test isolation and shared-machine safeguards. Avoid dumping process environments or silently replacing a chosen tool. |
| `mesa-handoff` | Keep | Starts the successor in the same worktree and stops the predecessor. A summary alone does neither. |
| `mesa-vault` | Keep | Defines scoped reads, locked notes, receipts and supersession (ADR-0031). |
| `project-brief`, `session-summary` | Keep both | Different inputs and destinations, a Project hub and a session note (`skills/landing.rs`). |
| `import-notes`, `vault-capture` | Keep both | Ordered snapshot markers versus selective JSON with deduplication and supersession (ADR-0023). |
| `git-text`, `bot-suggestions` | Keep both | Tool-free input handling, but one returns recipe text and the other validated suggestion JSON. |
| `cloud-logs` | Keep | Restricted queries, entry citations and the Apply query format. |
| `json-canvas`, `obsidian-bases`, `obsidian-cli`, `obsidian-markdown` | Keep unchanged | Optional third-party references for canvas, bases, command and note syntax. Project copies cannot serve installations without a checkout. |

`rust/mesa-core/build.rs` embeds the 15 library folders under `skills/`. The five pipeline skills have special launch rules in `sessions/run/headless.rs`. The two project skills stay out of that library. The Claude link shares the project reviewer with Codex and Antigravity. Other project skills belong to upstream sources in `skills-lock.json`.
