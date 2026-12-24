# ADR-0038: Mesa polls plan limits with each agent's own login

Status: accepted
Date: 2026-12-15

## Context

Epic #1313's first decision read plan limits only from what sessions report, and read no token. The owner reversed it for this purpose on 2026-12-15 (#1454): "add the polling provider and the use reset credits like orca does", and Codex and agy "follow how orca does it". What each provider offers is in `docs/spikes/usage-polling.md`.

## Decision

- **Claude Code.** Mesa reads Claude Code's own login from where Claude Code keeps it (the login Keychain item `Claude Code-credentials`, through `/usr/bin/security`, else `~/.claude/.credentials.json`), and uses its access token for one call only: `GET https://api.anthropic.com/api/oauth/usage`, with the `claude-code/<version>` user agent orca sends, as the endpoint is Claude Code's own. The token is held in memory for that call, passed to curl on stdin (never argv), never sent on to a redirect, and never written to a file, log, receipt, record, error or output. Mesa never refreshes it, never sends it anywhere else, and never stores a copy.
- **Codex.** Mesa never reads Codex's token. It runs a short-lived `codex app-server` and asks it `account/rateLimits/read` and `account/rateLimitResetCredit/consume`; Codex uses its own login. A Codex too old for these says so; there is no fallback to Codex's backend with its token.
- **Antigravity.** Mesa runs `agy usage` as orca does; agy uses its own login.
- **Switches.** `usage.polling.claude` and `usage.polling.codex` (default on, as orca) stop every request when `off`, a manual refresh included; Antigravity keeps `usage.limits.antigravity`.
- **When.** Only the app polls, while its window is visible and focused (once after start, every 15 minutes, and on return to the front when the last check is over 5 minutes old), plus `mesa usage limits --refresh` once. A failure backs off; a 401 holds until a refresh, or until the agent's program signed in again: Mesa sees that its sign-in's file was written, or that Claude Code has a sign-in where it had none.
- **Reset credits.** A Codex reset is spent only after the person confirms, and each attempt is written with a fresh idempotency key before the call and settled after, so a retry reuses the key and never spends a second credit. An attempt is settled only once its outcome is known, so its key is kept however late the retry.

## Consequences

- The gauges are fresh with no session open, and model-specific weeks, credits and Codex reset credits show.
- The Claude endpoint is undocumented and may change; a change shows as `unavailable` and the sessions' own readings take over.
- A test runs the polls against fakes and searches every output and written file for the token.
