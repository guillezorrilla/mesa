// Words to a bot or a group from the phone: what names one send, and what came of it.
import { z } from 'zod';

/** Names one send, so the same one asked again after a dropped connection is not done again. */
export const sendKey = z.string().min(16).max(64);

/**
 * What came of words to a bot: `held` until it is resumed, `stale` when the item asks something else by
 * now, `uncertain` when they may have arrived; `ask` and `blocked` are the guardrail's.
 */
export const botSaid = z.object({
  status: z.enum(['started', 'sent', 'answered', 'held', 'stale', 'uncertain', 'ask', 'blocked']),
  session: z.string().optional(),
  reason: z.string().optional(),
});
export type BotSaid = z.infer<typeof botSaid>;
