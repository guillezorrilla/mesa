import { createHash } from 'node:crypto';
import { z } from 'zod';
import type { UsageRecord } from './records.js';

/** A model's list price in USD per million tokens; a cache write defaults to 1.25x input. */
export const PriceRatesSchema = z.strictObject({
  input: z.number().finite().nonnegative(),
  output: z.number().finite().nonnegative(),
  cacheRead: z.number().finite().nonnegative(),
  cacheWrite: z.number().finite().nonnegative().optional(),
});
export type PriceRates = z.infer<typeof PriceRatesSchema>;

type Price = PriceRates & {
  asOf: string;
  /** Anthropic splits cache writes by lifetime (5 minutes, 1 hour); OpenAI has one write rate. */
  provider?: 'anthropic' | 'openai';
  /** Every rate multiplied once a request's prompt (input, cache reads and writes) passes a size. */
  long?: { above: number; input: number; output: number };
};

const anthropic = (input: number, output: number, cacheRead: number, asOf: string) =>
  ({ input, output, cacheRead, asOf, provider: 'anthropic' }) as const;

/**
 * Standard API list prices. Anthropic's from the claude-api skill's model table (cached
 * 2026-11-03): cache writes 1.25x input for 5 minutes and 2x for 1 hour, cache reads as each model
 * lists. Haiku 5.5 is 5x past a 100K prompt. OpenAI's from developers.openai.com model pages
 * (2026-12-10): writes 1.25x input, a prompt past 272K costs 2x input and cache, 1.5x output.
 * A model missing here is priced from `usage.prices` in the profile config, or stays unknown.
 */
const PRICES = new Map<string, Price>(
  Object.entries({
    'claude-fable-5-2': anthropic(8, 40, 0.2, '2026-11-03'),
    'claude-mythos-5-2': anthropic(8, 40, 0.2, '2026-11-03'),
    'claude-fable-5-1': anthropic(10, 50, 0.25, '2026-09-25'),
    'claude-mythos-5-1': anthropic(10, 50, 0.25, '2026-09-25'),
    'claude-fable-5': anthropic(10, 50, 1, '2026-09-25'),
    'claude-opus-5-5': anthropic(4, 20, 0.2, '2026-09-28'),
    'claude-opus-5': anthropic(5, 25, 0.5, '2026-09-25'),
    'claude-opus-4-8': anthropic(5, 25, 0.5, '2026-09-25'),
    'claude-opus-4-7': anthropic(5, 25, 0.5, '2026-09-25'),
    'claude-opus-4-6': anthropic(5, 25, 0.5, '2026-09-25'),
    'claude-sonnet-5-5': anthropic(2, 10, 0.2, '2026-09-25'),
    'claude-sonnet-5': anthropic(2, 10, 0.2, '2026-09-25'),
    'claude-sonnet-4-6': anthropic(3, 15, 0.3, '2026-09-25'),
    'claude-haiku-5-5': {
      ...anthropic(0.1, 0.5, 0.01, '2026-10-06'),
      long: { above: 100_000, input: 5, output: 5 },
    },
    'claude-haiku-4-5': anthropic(1, 5, 0.1, '2026-09-25'),
    'gpt-6-astra': {
      input: 10,
      output: 50,
      cacheRead: 1,
      cacheWrite: 12.5,
      asOf: '2026-12-10',
      provider: 'openai',
      long: { above: 272_000, input: 2, output: 1.5 },
    },
  } satisfies Record<string, Price>),
);

/** Fast mode is twice the standard rates on every model that offers it (Claude and OpenAI). */
const TIERS = new Map([['fast', 2]]);

/**
 * The id a price is listed under: no provider prefix (`openai/`, `us.anthropic.`) and no dated
 * snapshot (`-20251001`, `@20251001`, `-2026-10-01`, Bedrock's `-v1:0`).
 */
export const priceAlias = (model: string) =>
  model
    .toLowerCase()
    .replace(/^.*\//, '')
    .replace(/^(?:[a-z]+\.)?anthropic\./, '')
    .replace(/(?:[-@]\d{8}|-\d{4}-\d{2}-\d{2})?(?:-v\d+:\d+)?$/, '');

const UNKNOWN = { priceVersion: null, estimatedCostUsd: null };

/**
 * Prices usage readings at report time from the built-in list prices, with `overrides` (the
 * profile's `usage.prices`) winning, so a new model or a price change reprices all history at
 * once. `version` changes whenever the effective prices do.
 */
export function listPricing(overrides: Record<string, PriceRates> = {}) {
  const custom = new Map(
    Object.entries(overrides).map(([model, rates]) => [priceAlias(model), rates]),
  );
  const version = createHash('sha256')
    .update(JSON.stringify([...PRICES, ...TIERS, ...custom]))
    .digest('hex')
    .slice(0, 16);

  /** A reading's estimated cost; null when its model, tier or token split has no price. */
  function price(row: Pick<UsageRecord, 'model' | 'tokens' | 'tier'>) {
    const { tokens } = row;
    // A reading with no tokens (such as model `<synthetic>`) costs nothing, priced or not.
    if (Object.values(tokens).every((value) => value === 0))
      return { priceVersion: null, estimatedCostUsd: 0 };
    const alias = row.model ? priceAlias(row.model) : undefined;
    if (!alias) return UNKNOWN;
    const own = custom.get(alias);
    const rates: Price | undefined = own ? { ...own, asOf: 'config' } : PRICES.get(alias);
    const times = row.tier === undefined ? 1 : TIERS.get(row.tier);
    if (!rates || times === undefined) return UNKNOWN;
    const { input, output, cacheRead, cacheWrite, cacheWrite5m, cacheWrite1h } = tokens;
    if (input === null || output === null || cacheRead === null || cacheWrite === null)
      return UNKNOWN;
    const write = rates.cacheWrite ?? rates.input * 1.25;
    let writes: number;
    if (cacheWrite5m !== null && cacheWrite1h !== null) {
      if (cacheWrite5m + cacheWrite1h !== cacheWrite) return UNKNOWN;
      writes = cacheWrite5m * write + cacheWrite1h * rates.input * 2;
    } else if (rates.provider === 'anthropic' && cacheWrite > 0) {
      // Which lifetime the writes had is unknown, and the two differ in price.
      return UNKNOWN;
    } else writes = cacheWrite * write;
    const long =
      rates.long && input + cacheRead + cacheWrite > rates.long.above ? rates.long : null;
    const prompt = input * rates.input + cacheRead * rates.cacheRead + writes;
    return {
      priceVersion: `${alias}:${rates.asOf}:${row.tier ?? 'standard'}-api`,
      estimatedCostUsd:
        (times * ((long?.input ?? 1) * prompt + (long?.output ?? 1) * output * rates.output)) /
        1_000_000,
    };
  }

  return {
    version,
    price,
    /** `rows` with their prices as of now. */
    priced: (rows: UsageRecord[]) => rows.map((row) => ({ ...row, ...price(row) })),
  };
}
