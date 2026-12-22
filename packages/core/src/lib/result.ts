// The envelope every `mesa --json` command prints and the app's run_mesa bridge returns.

export const EXIT_CODES = {
  ok: 0,
  internal: 1,
  usage: 2,
  not_found: 3,
  invalid_config: 4,
  guardrail_blocked: 5,
  tmux_unavailable: 6,
  agent_unavailable: 7,
  /** A note marked `locked: true`, or a vault lock another process holds. */
  locked: 8,
  /** A wait Mesa gave up on: a headless run past its `--timeout`. */
  timeout: 9,
  /** A command from a project's own files that this profile has not approved (ADR-0013). */
  needs_approval: 10,
  /** The company's settings (CONTEXT.md, Managed config) forbid it. */
  managed_blocked: 1,
  /** The company's settings cannot be used, so nothing new starts. */
  managed_invalid: 1,
} as const;

export type ErrorCode = Exclude<keyof typeof EXIT_CODES, 'ok'>;

type MesaErrorBody = { code: ErrorCode; message: string; details?: unknown };
type Ok<T> = { ok: true; data: T };
type Fail = { ok: false; error: MesaErrorBody };
export type Result<T> = Ok<T> | Fail;

export class MesaError extends Error {
  readonly code: ErrorCode;
  readonly details?: unknown;

  constructor(code: ErrorCode, message: string, details?: unknown) {
    super(message);
    this.name = 'MesaError';
    this.code = code;
    this.details = details;
  }
}
