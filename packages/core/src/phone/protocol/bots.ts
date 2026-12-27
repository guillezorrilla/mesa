import { z } from 'zod';

/** An open Home row. A decision gate takes precedence over the worker it holds. */
const botItem = z.object({
  id: z.string(),
  title: z.string(),
  detail: z.string().optional(),
  gate: z.string().optional(),
  session: z.string().nullish(),
});

const phoneBot = z.object({
  id: z.string(),
  name: z.string(),
  purpose: z.string(),
  home: z.string().nullable(),
  needsYou: z.number().int().nonnegative(),
  needs: z.array(botItem),
  inProgress: z.array(botItem),
});
export type PhoneBot = z.infer<typeof phoneBot>;

export const botCalls = [z.object({ method: z.literal('bots') })] as const;
export const botResults = { bots: z.object({ bots: z.array(phoneBot) }) };
