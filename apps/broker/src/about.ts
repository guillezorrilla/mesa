import type { Env } from './broker.js';
import { PROVIDERS } from './oauth/providers.js';
import type { ShareLimits } from './shares/limits.js';

/**
 * `GET /about`: that this is a Broker, and which of its parts are set up, for a company that checks its
 * own (docs/broker.md). It names no value of a secret. rust/mesa-core/src/sources/about.rs reads it.
 */
export const about = (
  env: Env,
  has: { shares: boolean; pairings: boolean },
  limits: ShareLimits,
) => ({
  broker: 'mesa',
  sources: Object.entries(PROVIDERS)
    .filter(([, { env: named }]) => env[named.clientId] && env[named.clientSecret])
    .map(([source]) => source),
  shareMaxBytes:
    has.shares && env.SHARES_ADDRESS_KEY && env.SHARING !== 'off' ? limits.maxBytes : null,
  phone: has.pairings,
});
