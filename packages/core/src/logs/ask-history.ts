import { z } from 'zod';
import { CloudViewSchema } from './gcp-config.js';
import { OWN_FILTERS } from './own-filters.js';

/** The filters a turn was asked with, as a saved view holds them, without a name. */
const FiltersSchema = CloudViewSchema.omit({ name: true }).extend({
  since: z.string().optional(),
  trace: z.string().optional(),
  all: z.boolean().optional(),
});

/** A Logging query an Ask ran: the filter, and the project when it read one only. */
const QuerySchema = z.object({
  project: z.string().optional(),
  filter: z.string(),
  /** What the run asked for itself (own-filters.ts): what Run and Save as view apply. */
  own: FiltersSchema.pick(OWN_FILTERS).partial().optional(),
});
export type AskQuery = z.infer<typeof QuerySchema>;
export type AskOwn = NonNullable<AskQuery['own']>;

/** A cited entry, kept with its turn (masked, its stack folded) so a handoff carries it. */
const EntrySchema = z.object({
  project: z.string(),
  id: z.string(),
  time: z.string(),
  severity: z.string(),
  service: z.string().nullable(),
  message: z.string(),
  trace: z.string().nullable(),
  fields: z.record(z.string(), z.string()),
});

const TurnSchema = z.object({
  at: z.string(),
  question: z.string(),
  query: FiltersSchema,
  answer: z.string(),
  cited: z.array(z.string()),
  queries: z.array(QuerySchema),
  session: z.string(),
  /** The registered project whose code the run read; none when it read none. */
  code: z.string().optional(),
  /** The model that answered, how long the run took and what it cost. */
  agent: z.string().optional(),
  model: z.string().optional(),
  durationMs: z.number().optional(),
  costUsd: z.number().optional(),
  /** The entries it cited that it was given, as it read them. */
  entries: z.array(EntrySchema).optional(),
});
export type AskTurn = z.infer<typeof TurnSchema>;

const ConversationSchema = z.object({ id: z.string(), turns: z.array(TurnSchema).min(1) });
export type CloudAsk = z.infer<typeof ConversationSchema>;
