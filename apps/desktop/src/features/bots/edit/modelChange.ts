/** What another pick of agent and model changes of a bot that runs on `agent`. */
export const modelChange = (agent: string, to: { agent: string; model: string }) =>
  to.agent === agent
    ? { model: to.model }
    : // The models and efforts are the agent's own.
      { agent: to.agent, model: to.model, effort: '', workerModel: '', workerEffort: '' };
