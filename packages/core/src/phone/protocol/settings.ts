import { z } from 'zod';
import { AGENT_NAMES } from '../../agents/names.js';

// Each choice gets a fresh confirmation. A model switch can change the available efforts.
const settings = z.object({
  agent: z.enum(AGENT_NAMES),
  terminal: z.literal(true).optional(),
  model: z.string().optional(),
  effort: z.string().optional(),
  effortQueued: z.string().optional(),
  models: z.array(z.string()),
  efforts: z.array(z.string()),
  defaultModel: z.string().optional(),
  modelLabels: z.record(z.string(), z.string()).optional(),
});

export const settingsCalls = [
  z.object({ method: z.literal('settings'), id: z.string() }),
  z.object({
    method: z.literal('restart-model'),
    since: z.string().min(1).max(64),
    id: z.string(),
    model: z.string().min(1).max(200),
  }),
  z
    .object({
      method: z.literal('set-settings'),
      id: z.string(),
      model: z.string().min(1).max(200).optional(),
      effort: z.string().min(1).max(64).optional(),
    })
    .refine(({ model, effort }) => (model === undefined) !== (effort === undefined)),
] as const;
export const settingsResults = { settings, 'set-settings': settings, 'restart-model': settings };
