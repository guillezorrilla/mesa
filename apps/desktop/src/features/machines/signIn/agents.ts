import type { SetupStep, SetupStepId } from '@mesa/core';

const AGENTS: readonly SetupStepId[] = ['claude', 'codex', 'antigravity'];

/** The agents' sign-ins among a machine's steps. */
export const agentsOf = (steps: readonly SetupStep[] = []) =>
  AGENTS.flatMap((id) => steps.filter((step) => step.id === id));
