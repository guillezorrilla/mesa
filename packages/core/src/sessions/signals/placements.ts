import { z } from 'zod';
import { AGENT_STATES } from '../../agents/states.js';
import { SYSTEM_ONE_PROVIDERS, type SystemOneProvider } from '../../decisions/systemone.js';

/** What one ask came to, as a row shows it: the model id asked, and how its answer went. */
const AskSchema = z.strictObject({
  /** The model id asked (`jev-1.13.0`, `clef`). */
  model: z.string(),
  margin: z.number().min(0).max(1).optional(),
  latencyMs: z.number().nonnegative().optional(),
  inputTokens: z.number().nonnegative().optional(),
  /** Why the rules' state stands: the model abstained, failed, or was not asked. */
  fallbackReason: z.string().optional(),
});

/** One reply for one key: the state the model placed, if its answer was accepted, and the ask. */
const ReplySchema = z.strictObject({
  key: z.string(),
  at: z.iso.datetime(),
  placed: z
    .strictObject({
      state: z.enum(AGENT_STATES),
      /** The model's probability for that state. */
      confidence: z.number().min(0).max(1),
      source: z.enum(SYSTEM_ONE_PROVIDERS),
    })
    .optional(),
  /** The model's probability per state, kept with the reply whether it was accepted or not. */
  probabilities: z.record(z.string(), z.number().min(0).max(1)).optional(),
  ask: AskSchema,
});
export type PlacementReply = z.infer<typeof ReplySchema>;

/**
 * How a row was placed, for `mesa show --json` and the app: `rules`, or the model whose answer
 * stands, with the model's reply for this screen; `pending` while an ask is wanted.
 */
export type Supervision = Partial<z.infer<typeof AskSchema>> & {
  source: 'rules' | SystemOneProvider;
  pending?: true;
};
