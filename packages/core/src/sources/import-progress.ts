import { z } from 'zod';

const ProgressSchema = z.strictObject({
  pid: z.number().int(),
  startedAt: z.string(),
  phase: z.enum(['fetching', 'notes']),
  done: z.number().int().nonnegative(),
  total: z.number().int().nonnegative(),
});
/** A project's running import, as `mesa import status` shows it. */
export type ImportProgress = Omit<z.infer<typeof ProgressSchema>, 'pid'>;
