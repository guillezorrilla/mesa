import type { InstructionStatus } from './instructions.js';

// Whether a session's agent can reach decision assistance (#463, ADR-0019), in the instruction
// status's words plus `disabled`: the decision command (`mesa decisions evaluate`) and automatic
// advice (its turn hook), each configured or why not, beside when Mesa last saw it used.
// Configuration, not proof: only the provider's transcript shows the agent read the advice.

export type DeliveryStatus = {
  state: InstructionStatus['state'] | 'disabled';
  reason: string;
  /** When Mesa last saw it happen: the command called from the session, advice sent. */
  observedAt?: string;
};

export type DecisionDeliveryStatus = { tool: DeliveryStatus; advice: DeliveryStatus };
