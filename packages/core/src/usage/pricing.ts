import { z } from 'zod';

/** A model's list price in USD per million tokens; a cache write defaults to 1.25x input. */
export const PriceRatesSchema = z.strictObject({
  input: z.number().finite().nonnegative(),
  output: z.number().finite().nonnegative(),
  cacheRead: z.number().finite().nonnegative(),
  cacheWrite: z.number().finite().nonnegative().optional(),
});
