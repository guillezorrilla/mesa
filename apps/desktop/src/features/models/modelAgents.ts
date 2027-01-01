import type { AgentModelsReport } from '@mesa/core';
import { AGENT_NAMES, type Agent } from '@mesa/core/browser';

/** The agents a picker offers: Antigravity where it is installed, or where it is `set` already. */
export const modelAgents = (models: AgentModelsReport | undefined, set?: string): Agent[] =>
  AGENT_NAMES.filter(
    (agent) => agent !== 'antigravity' || models?.antigravity !== undefined || set === agent,
  );
