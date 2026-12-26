import { z } from 'zod';
import { EvaluationSchema } from './evaluate.js';

/** One evaluation as the session's use shows it: no packet, no answer text. */
const UseSchema = z.strictObject({
  at: z.iso.datetime(),
  ...EvaluationSchema.pick({
    site: true,
    mode: true,
    status: true,
    model: true,
    margin: true,
    latencyMs: true,
    inputTokens: true,
    costUsd: true,
    cached: true,
    reason: true,
  }).shape,
});
export type DecisionUse = z.infer<typeof UseSchema>;
