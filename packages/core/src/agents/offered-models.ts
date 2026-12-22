// The models an agent offers now, as `mesa agents models` reads them from the agents
// themselves (rust/mesa-core/src/agents/models.rs), and the names a person reads for them.

import { modelLabel } from './names.js';

/** The newest model of one family: `id` starts a session on it, `resolved` is what it is now. */
export type AgentModel = {
  id: string;
  name: string;
  resolved?: string;
  /** What it is for, in the agent's own words. */
  hint?: string;
  /** Its context window, in tokens. */
  context?: number;
};

/** An agent's models, and the one a session with no model of its own runs, by id. */
export type AgentModels = { models: AgentModel[]; default?: string };

/** What `mesa agents models --json` gives; Antigravity's only where it is installed. */
export type AgentModelsReport = Record<'claude' | 'codex', AgentModels> &
  Partial<Record<'antigravity', AgentModels>>;

/** `opus[1m]` is `opus`, which has the long context by itself. */
const plain = (id: string) => id.replace(/\[1m\]$/, '');

/** The offered model that `id` is, by its alias or its full id. */
export const offeredModel = (offered: AgentModels | undefined, id: string) =>
  offered?.models.find((m) => m.id === plain(id) || m.resolved === plain(id));

/** A model as a person reads it, also one that is not offered, or before the list is read. */
export function offeredName(offered: AgentModels | undefined, id: string) {
  const known = offeredModel(offered, id)?.name;
  if (known) return known;
  const name = plain(id);
  // An alias is one word: `opus`.
  return /^[a-z]+$/.test(name) ? `${name[0]?.toUpperCase()}${name.slice(1)}` : modelLabel(name);
}

/** The default as a person reads it, with the model it is now: `Default (Opus 5.6)`. */
export const defaultName = (offered: AgentModels | undefined) =>
  offered?.default ? `Default (${offeredName(offered, offered.default)})` : 'Default';

/** A context window in short: 1M, 272K. */
export const contextSize = (tokens: number) =>
  tokens >= 1_000_000 ? `${Math.floor(tokens / 100_000) / 10}M` : `${Math.round(tokens / 1000)}K`;
