/**
 * How each of Mesa's own Claude skill runs starts, instead of with the person's default model and
 * full setup (ADR-0012 amendment, ADR-0023, docs/spikes/token-usage.md): `model`, the cheapest that
 * does the job (Haiku, about a twentieth of Opus's cost per run, for short text from given input;
 * Sonnet for import notes, which read and write several vault notes); `vault`, whether it may run
 * Mesa's vault commands unasked (mesa-commands.ts), with none of the person's MCP servers, user
 * settings, plugins or hooks; and `effort`, low where it only writes short text. Any other skill runs as
 * the person's sessions do.
 */
export type ClaudeRunProfile = { model: string; vault: boolean; effort?: 'low' };
