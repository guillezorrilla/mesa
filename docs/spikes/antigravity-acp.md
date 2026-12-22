# Spike: Antigravity CLI 1.6.2 for Chat, workers and bots

Date: 2026-12-22. Tested `agy 1.6.2` signed in on macOS, first alone in throwaway Git checkouts, then under a disposable Mesa profile with an invented project and a bare local remote. The owner's own settings and hooks file were not changed: test hooks were in the project's `.agents/hooks.json`, and folders were trusted for one launch with `--settings`. It follows [antigravity-cli.md](antigravity-cli.md), which looked at 1.2.12.

## The ACP server

`agy acp` speaks JSON-RPC 2.0, a line each way.

- `initialize`, then `session/new {cwd, mcpServers}` gives `sessionId` and `configOptions`: `model`, `thought_level` (`low`, `medium`, `high`, `xhigh`) and `mode` (`default`, `accept-edits`, `auto`, `plan`). `session/set_config_option` changes one and answers with all of them; a model comes with a level of its own, so the level is set after it.
- It starts in `default`, which asks, though the terminal's own default is `auto`. It takes `--add-dir`, `--sandbox` and `--dangerously-skip-permissions`, and no `--model`, `--mode` or `--settings`.
- `session/prompt` streams `session/update` (thought and message chunks, tool calls and their results) and answers when the turn ends. One prompt at a time.
- `session/resume` keeps the conversation, replays nothing and forgets the model and mode. A conversation resumes in the terminal (`--conversation`) and back.
- `session/request_permission` offers allow once and reject once. A rejection ends the turn, with no `Stop` hook. `session/cancel` was answered in 40 ms, with no `Stop` hook either.
- A prompt that starts with `/goal` runs its goal command, in ACP and in the terminal.

## Modes

- `--mode` takes `accept-edits`, `auto` and `plan`. Asking each time is `--settings '{"agentMode":"","toolPermission":"request-review"}'`, which holds for that launch and is not saved.
- In `auto` a command runs in a sandbox with no network and no writes to `.git`. With `BypassSandbox` set on the call it runs outside, after Antigravity's own review. Told so in its brief, a bot on `trust` wrote a file, committed it on its branch and pushed it without asking.
- That review is not always a yes: it asked the person before a worker's `mesa report done`. The host answers for Mesa's own commands since; the next worker reported, and its bot had the report.

## Hooks and transcripts

- The hooks run in ACP and in the terminal: `PreInvocation` (`invocationNum` 0 is a new prompt), `PostToolUse`, `Stop`. A tool's hook needs `{matcher, hooks}`; the others are a plain list. Words for the agent go in `injectSteps`, and `{"decision": "continue", "reason"}` from `Stop` gives it another turn.
- No hook says that a permission is asked for, nor what the reply was. The reply is in the transcript by the time `Stop` runs.
- `~/.gemini/antigravity-cli/brain/<conversation>/.system_generated/logs/transcript_full.jsonl` has the prompts, replies, thoughts, tool calls with their results, and tokens a reply.

## Mesa, live

On the disposable profile, in one Structured session: the reply named the Mesa session id from the injected instructions; a shell command showed a permission card, allowed once and denied once with a typed reason the agent then followed; an interrupt left it idle; the model, effort and mode changed while it ran; `/goal` made its file; and it went to Terminal view and back with its conversation. Context use read 2% of 1,048,576.

## Not checked

Models that are not Gemini, images in a prompt, `agy` older than 1.6.2 in Structured view, and its native conversation list.
