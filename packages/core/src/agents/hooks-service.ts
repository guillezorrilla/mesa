import type * as antigravityMount from './antigravity/mesa-mount.js';
import type { ClaudeHooksStatus } from './claude/hooks.js';
import type * as codex from './codex/hooks.js';

export type TmuxHookStatus = { socket: string; server: boolean; paneDied: boolean };
export type HooksStatus = ClaudeHooksStatus & {
  codex: codex.CodexHooksStatus;
  antigravity: {
    path: string;
    installed: boolean;
    stale: boolean;
    events: { PreInvocation: boolean };
  };
  /** Antigravity's mesa-vault and mesa-decisions entries, which install now removes (ADR-0031). */
  antigravityMounts: antigravityMount.MesaMountStatus;
  tmux: TmuxHookStatus;
  /** Mesa's hooks were installed once and `mesa hooks install` would now update them. */
  needsUpdate: boolean;
};
