import { CODEX_PRESETS } from '../../agents/codex/presets.js';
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
};

/** Claude Code's permission modes as Claude Desktop names them, in its order. */
const CLAUDE_MODES: ControlChoice[] = [
  { id: 'auto', label: 'Auto', description: 'Claude handles permission decisions' },
  { id: 'manual', label: 'Manual', description: 'Always ask before making changes' },
  { id: 'acceptEdits', label: 'Accept edits', description: 'Automatically accept all file edits' },
  { id: 'plan', label: 'Plan', description: 'Create a plan before making changes' },
  { id: 'bypassPermissions', label: 'Bypass permissions', description: 'Accepts all permissions' },
];

/** The efforts each agent starts with (rust/mesa-core/src/agents/command.rs). */
const START_EFFORTS = {
  claude: ['low', 'medium', 'high', 'xhigh', 'max'],
  codex: ['minimal', 'low', 'medium', 'high', 'xhigh'],
} as const;

/** The efforts a session of `agent` not started yet can be given. */
export const startEfforts = (agent: 'claude' | 'codex') =>
  START_EFFORTS[agent].map((id): ControlChoice => ({ id, label: effortLabel(id) }));

/** What a session's pickers need of its controls (SessionControls). */
type Controls = {
  agent: 'claude' | 'codex';
  models: string[];
  efforts: readonly string[];
  modes: readonly string[];
  /** Codex's names for its models, from its model list. */
  modelLabels?: Record<string, string>;
};

/** A model's name: Codex's from its session, Claude's from the models it `offered`. */
export function modelChoiceLabel(
  controls: Pick<Controls, 'agent' | 'modelLabels'>,
  id: string,
  offered?: AgentModels,
) {
  if (controls.agent === 'codex') return controls.modelLabels?.[id] ?? id;
  return CLAUDE_MORE_MODELS.find((m) => m.id === id)?.label ?? offeredName(offered, id);
}

/** An effort as a person reads it: `xhigh` as Extra. */
export const effortLabel = (effort: string) => EFFORT_LABELS[effort] ?? effort;

/** A mode as a person reads it, with what it does. */
export function modeChoice(agent: 'claude' | 'codex', id: string): ControlChoice {
  const all: readonly ControlChoice[] = agent === 'claude' ? CLAUDE_MODES : CODEX_PRESETS;
  return all.find((m) => m.id === id) ?? { id, label: id };
}

/**
 * A session's pickers: its main models (those Claude `offered`, or Codex's first four), the rest
 * under More models, its efforts and its modes, each with the name a person reads.
 */
export function controlChoices(controls: Controls, offered?: AgentModels) {
  const named = (id: string) => ({ id, label: modelChoiceLabel(controls, id, offered) });
  const claude = controls.agent === 'claude';
  // Until the list is read, the aliases the session names itself.
  const families = offered?.models.map(({ id }) => id) ?? ['opus', 'fable', 'sonnet', 'haiku'];
  const main = claude
    ? families.filter((id) => controls.models.includes(id))
    : controls.models.slice(0, 4);
  const more = claude ? CLAUDE_MORE_MODELS : controls.models.slice(4).map(named);
  return {
    models: main.map(named),
    more,
    efforts: controls.efforts.map((id) => ({ id, label: effortLabel(id) })),
    modes: controls.modes.map((id) => modeChoice(controls.agent, id)),
  };
}
