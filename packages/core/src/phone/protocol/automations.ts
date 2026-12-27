import { z } from 'zod';

const name = z.string().min(1).max(80);
// Identifies both the rule and the waiting event the person saw.
const revision = z.string().length(64);

export const automationCalls = [
  z.object({ method: z.literal('automations') }),
  z.object({ method: z.literal('automation-set'), name, enabled: z.boolean() }),
  z.object({ method: z.literal('automation-run'), name, revision, yes: z.boolean().optional() }),
] as const;

const run = z.object({
  id: z.string(),
  status: z.enum(['pending', 'queued', 'running', 'done', 'failed', 'cancelled', 'skipped']),
  at: z.string(),
  phone: z.boolean(),
});

const rule = z.object({
  name,
  enabled: z.boolean(),
  agent: z.string().nullable(),
  when: z.string(),
  runs: z.array(run).max(10),
  run: z.union([
    z.object({ reason: z.string() }),
    z.object({ revision, ask: z.boolean(), target: z.string().nullable() }),
  ]),
});
export type PhoneAutomation = z.infer<typeof rule>;

export const automationResults = {
  automations: z.object({ installed: z.boolean(), rules: z.array(rule) }),
  'automation-set': z.object({}),
  'automation-run': z.object({}),
};
