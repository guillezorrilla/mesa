# Polling the providers for plan limits, and spending a reset credit

Date: 2026-12-15. Issue #1454, epic #1313. Read, not run against a real account: Codex 0.177.4 (`codex app-server generate-json-schema`), Claude Code 2.1.347 (the strings in its binary), agy 1.5.31 (`agy usage --help`, and one `agy usage --output-format json` to see the shape), and orca (`stablyai/orca`, MIT) at commit `d7ecfc4e` (2026-12-15), `src/main/rate-limits/providers/`. The owner asked (2026-12-15) that Codex and agy follow orca.

## Question

How does each agent's plan limit get read with no session open, and how is a reset credit spent, through an interface the agent or orca already uses?

## Claude Code

- **Usage.** `GET https://api.anthropic.com/api/oauth/usage` with `Authorization: Bearer <access token>` and `anthropic-beta: oauth-2025-04-20` (orca `claude-oauth-usage-request.ts`; Claude Code's own binary carries the same path and beta). The answer has one object per window, `{utilization, resets_at}` (percent used, an ISO time): `five_hour`, `seven_day`, and one per model's week (`seven_day_opus`, `seven_day_sonnet`, and newer ones such as `seven_day_fable`), a `limits[]` list whose `weekly_scoped` entries name a model in `scope.model.display_name`, and overage credits as `spend` `{used, limit, percent, enabled}` (money in minor units) or, older, `extra_usage` `{is_enabled, monthly_limit, used_credits, utilization}` (orca `claude-usage-credits.ts`). Undocumented: orca and Claude Code use it, Anthropic does not publish it.
- **The token.** Claude Code keeps its login in the login Keychain, generic password service `Claude Code-credentials`, account the user's login name (`claude-code-user` when that name has other characters), value JSON `{claudeAiOauth: {accessToken, refreshToken, expiresAt, scopes, subscriptionType}}`; with no Keychain item, `~/.claude/.credentials.json` holds the same JSON (orca `claude-oauth-credentials.ts`, `runtime-auth/keychain.ts`). orca reads it with `/usr/bin/security find-generic-password -s ... -a ... -w`, the program Claude Code itself writes it with, so no Keychain prompt appears. orca never refreshes the token: an expired one reads as a 401 until Claude Code refreshes it.
- **401.** orca shows the login as stale and stops asking until the person refreshes or the token changes.
- **Reset credits.** orca also reads Claude "reset grants": `GET /api/oauth/usage?cedar_ember=1&skip_spend=1` with a `claude-cli/<version> (external, cli)` user agent, `cedar_ember: {eligible, grants: [{id, resets_left, usable_now, ends_at, clears}], next_grant_id}`, and spends one with `POST /api/organizations/<org uuid>/reset_rate_limits` `{program, grant_id, request_id}` (`claude-reset-grants.ts`, `claude-reset-grant-client.ts`). It is offered only to some accounts (`ineligible_reason`: `plan_ineligible`, `feature_disabled`, ...), and whether the owner's is one is known only from a live read, which this spike did not make. **Not built in #1454**: the design chosen in #1355 has the reset row for Codex only, and the Claude call needs the organization id and a Claude Code user agent Mesa would have to impersonate. A follow-up can add it once a read shows the owner's account is eligible.

## Codex

- **Usage.** Codex's app-server answers `account/rateLimits/read` (params `{excludeResetCreditDetails?}`) with `GetAccountRateLimitsResponse`: `rateLimits` (the plan's snapshot, the same shape as the `account/rateLimits/updated` notification Mesa already reads), `rateLimitsByLimitId` (one snapshot per metered limit, a model's included), and `rateLimitResetCredits: {availableCount, credits: [{id, expiresAt, grantedAt, resetType, status, title, description}] | null}`. Codex reads it with its own login; the token never leaves Codex.
- **Spending a reset.** `account/rateLimitResetCredit/consume` with `{idempotencyKey, creditId?}` answers `{outcome}`: `reset`, `nothingToReset` (no window is eligible), `noCredit`, or `alreadyRedeemed` (the same key already reset). The idempotency key is the at-most-once guarantee: a retry with the same key never spends a second credit.
- **How orca runs it.** A short-lived `codex -c approval_policy=never -c features.plugins=false app-server` over stdio: `initialize` (`clientInfo`), the `initialized` notification, the one request, then the child is ended (`codex-rpc-rate-limit-probe.ts`, `codex-read-only-app-server-args.ts`). A Codex without the method answers -32601; orca then falls back to `chatgpt.com/backend-api` with the token from `~/.codex/auth.json`. Mesa does not build that fallback: it says "update Codex" instead, so no Codex token is ever read by Mesa.

## Antigravity

orca reads agy's quota by running agy, never with a token of its own (`antigravity-usage-command.ts`): `agy usage --output-format json` on agy 1.5.22 or newer ("silent auth only"; print mode could open a browser sign-in), else `agy -p /usage --output-format json --print-timeout 20s` (1.1.11 to 1.5.21), with `AGY_CLI_DISABLE_AUTO_UPDATE=true` so no update runs during a read, a 30 s limit, buckets marked `disabled` left out, and a read that asks to sign in held until the person refreshes. The answer is the envelope Mesa already parses (`command.data.groups[].buckets[]`). agy has no reset credits. Mesa follows this in `usage/polling/antigravity_limits.rs`.

## When orca asks

Once the window is active after start, then about every 15 minutes while it stays visible and focused, when it returns to the front and the last check is over 5 minutes old, and on Refresh (orca's usage-tracking docs). A failure backs off; a sign-in failure waits for Refresh.

## Outcome

Build: Claude's usage read with its own token, Codex's read and reset through its app-server, agy through `agy usage`, on orca's schedule from the app. Not built: Claude reset grants (above), Codex's HTTP fallback for old CLIs. The token decision is ADR-0038.
