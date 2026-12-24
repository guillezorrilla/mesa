// A Structured session's model, effort and permission mode (ADR-0029, #1201), as its agent last
// confirmed them in its journal, and the changes Mesa makes to them through its host. Measured
// live on claude 2.1.325: `set_model` answers with the model and the next init names it; `/effort
// <level>` answers with a synthetic "Set effort level to <level>"; `set_permission_mode` answers
// with the mode and a `system/status` event. Codex takes a model and effort on its next turn.
// Antigravity confirms each change as it is asked (rust/mesa-core/src/agents/antigravity/acp.rs).

import type { PlanUsage } from '../../agents/claude/plan-usage.js';
import type { Agent } from '../../agents/names.js';

/** What a session's controls show, and what each picker offers. */
export type SessionControls = {
  session: string;
  agent: Agent;
  model?: string;
  effort?: string;
  /** Claude's permission mode (its `default` read as `manual`), Codex's approval preset or `plan`, or Antigravity's mode. */
  mode?: string;
  models: string[];
  efforts: readonly string[];
  /** The modes its picker offers: Claude's permission modes, Codex's approval presets and `plan`, or Antigravity's modes. */
  modes: readonly string[];
  /** The mode it started in, the picker's Default. */
  defaultMode?: string;
  /** Codex's and Antigravity's names for their models, and the one Codex runs by default. */
  modelLabels?: Record<string, string>;
  defaultModel?: string;
  /** The efforts each of Codex's models takes, by its id; `efforts` has those of the one it runs. */
  modelEfforts?: Record<string, string[]>;
  /** How much of its plan's limits is used, when the agent says it (Codex) or the profile's reading does (Antigravity). */
  limits?: { label: string; usedPercent: number; resetsAt?: string }[];
  /** The last `/usage` reply, Claude's alone, and the report it reads as when it names a limit. */
  usage?: string;
  usageReport?: PlanUsage;
  /** An effort asked for mid-turn, which Claude takes once the turn ends. */
  effortQueued?: string;
};

export type ControlChange = { model?: string; effort?: string; mode?: string };
