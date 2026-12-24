import type { AgentModelsReport } from '@mesa/core';
import { AGENT_NAMES, type Agent } from '@mesa/core/browser';

/** The agents a picker offers: Antigravity where it is installed, or where it is `set` already. */
export const modelAgents = (models: AgentModelsReport | undefined, set?: string): Agent[] =>
  AGENT_NAMES.filter(
    (agent) => agent !== 'antigravity' || models?.antigravity !== undefined || set === agent,
  );

/** The agents a session or a bot can be given; a bot never gets Antigravity. */
export const offeredAgents = (
  to: 'session' | 'bot',
  models: AgentModelsReport | undefined,
  set?: string,
): readonly Agent[] => (to === 'bot' ? ['claude', 'codex'] : modelAgents(models, set));
