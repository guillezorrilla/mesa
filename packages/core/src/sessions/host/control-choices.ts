import { CODEX_PRESETS } from '../../agents/codex/presets.js';
import type { Agent } from '../../agents/names.js';
import { type AgentModels, offeredName } from '../../agents/offered-models.js';

// What a Structured session's model, effort and mode pickers show (#1222): each choice's id, the
// name a person reads, and a line on what it does. The models and their names are the agents' own
// (agents/offered-models.ts).

/** One entry of a picker: what Mesa sends, and what a person reads. */
export type ControlChoice = { id: string; label: string; description?: string };

/** What Claude Code takes by name besides its models, under More models. */
const CLAUDE_MORE_MODELS: ControlChoice[] = [
  { id: 'best', label: 'Best available' },
  { id: 'opusplan', label: 'Opus in plan mode, Sonnet otherwise' },
];

const EFFORT_LABELS: Record<string, string> = {
  minimal: 'Minimal',
  low: 'Low',
  medium: 'Medium',
  high: 'High',
  xhigh: 'Extra',
  max: 'Max',
  ultra: 'Ultra',
};

/** Claude Code's permission modes as Claude Desktop names them, in its order. */
const CLAUDE_MODES: ControlChoice[] = [
  { id: 'auto', label: 'Auto', description: 'Claude handles permission decisions' },
  { id: 'manual', label: 'Manual', description: 'Always ask before making changes' },
  { id: 'acceptEdits', label: 'Accept edits', description: 'Automatically accept all file edits' },
  { id: 'plan', label: 'Plan', description: 'Create a plan before making changes' },
  { id: 'bypassPermissions', label: 'Bypass permissions', description: 'Accepts all permissions' },
];

/** Antigravity's modes in Claude's order, by the names its own `/config` has for them. */
const ANTIGRAVITY_CHOICES: ControlChoice[] = [
  { id: 'auto', label: 'Auto', description: 'Edits files and runs commands it judges safe' },
  { id: 'default', label: 'Request review', description: 'Asks before edits and commands' },
  { id: 'accept-edits', label: 'Accept edits', description: 'Asks before it runs a command' },
  { id: 'plan', label: 'Plan', description: 'Create a plan before making changes' },
  // Not one of its modes: what it runs in when started with its checks off.
  { id: 'skip-permissions', label: 'Bypass permissions', description: 'Accepts all permissions' },
];
const MODE_CHOICES: Record<Agent, readonly ControlChoice[]> = {
  claude: CLAUDE_MODES,
  codex: [
    ...CODEX_PRESETS,
    { id: 'plan', label: 'Plan', description: 'Create a plan before making changes' },
  ],
  antigravity: ANTIGRAVITY_CHOICES,
};

/** The efforts each agent starts with (rust/mesa-core/src/agents/command.rs). */
const START_EFFORTS = {
  claude: ['low', 'medium', 'high', 'xhigh', 'max'],
  codex: ['minimal', 'low', 'medium', 'high', 'xhigh'],
  antigravity: ['low', 'medium', 'high', 'xhigh'],
} as const;

/** The efforts a session of `agent` not started yet can be given. */
export const startEfforts = (agent: Agent) =>
  START_EFFORTS[agent].map((id): ControlChoice => ({ id, label: effortLabel(id) }));

/** What a session's pickers need of its controls (SessionControls). */
type Controls = {
  agent: Agent;
  model?: string;
  models: string[];
  efforts: readonly string[];
  /** The efforts each model takes, where the agent lists them. */
  modelEfforts?: Record<string, string[]>;
  modes: readonly string[];
  /** The agent's names for its models, from the session's own list; Claude's has none. */
  modelLabels?: Record<string, string>;
};

/** A model's name: from its session, or Claude's from the models it `offered`. */
export function modelChoiceLabel(
  controls: Pick<Controls, 'agent' | 'modelLabels'>,
  id: string,
  offered?: AgentModels,
) {
  if (controls.agent !== 'claude') return controls.modelLabels?.[id] ?? offeredName(offered, id);
  return CLAUDE_MORE_MODELS.find((m) => m.id === id)?.label ?? offeredName(offered, id);
}

/** An effort as a person reads it: `xhigh` as Extra. */
export const effortLabel = (effort: string) => EFFORT_LABELS[effort] ?? effort;

/** A mode as a person reads it, with what it does. */
export function modeChoice(agent: Agent, id: string): ControlChoice {
  return MODE_CHOICES[agent].find((m) => m.id === id) ?? { id, label: id };
}

/**
 * A session's pickers: its main models (those Claude `offered`, or another agent's first four), the rest
 * under More models, the efforts its model takes and its modes, each with the name a person reads.
 */
export function controlChoices(controls: Controls, offered?: AgentModels) {
  const named = (id: string) => ({ id, label: modelChoiceLabel(controls, id, offered) });
  const claude = controls.agent === 'claude';
  const main = claude
    ? // Until the list is read, the aliases the session names itself.
      (offered?.models.map(({ id }) => id) ?? controls.models)
    : controls.models.slice(0, 4);
  const more = claude ? CLAUDE_MORE_MODELS : controls.models.slice(4).map(named);
  const efforts = controls.modelEfforts?.[controls.model ?? ''] ?? controls.efforts;
  return {
    models: main.map(named),
    more,
    efforts: efforts.map((id) => ({ id, label: effortLabel(id) })),
    modes: controls.modes.map((id) => modeChoice(controls.agent, id)),
  };
}
