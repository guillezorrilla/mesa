// A row of a bot's Home as the phone has it, on its own page and in a group.
import { z } from 'zod';

/** An open Home row. A decision gate takes precedence over the worker it holds. */
export const botItem = z.object({
  id: z.string(),
  title: z.string(),
  detail: z.string().optional(),
  gate: z.string().optional(),
  session: z.string().nullish(),
  /** The item's number; none on a row that is no item, or from a Mac with no item pages. */
  number: z.number().optional(),
});
