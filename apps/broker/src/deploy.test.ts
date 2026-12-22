// What a deploy of wrangler.toml does to the broker's addresses, read as wrangler reads it.
import { fileURLToPath } from 'node:url';
import { expect, test } from 'vitest';
import { unstable_readConfig } from 'wrangler';
import { PROVIDERS } from './providers.js';

const BEFORE = 'https://mesa-broker.guillecoto94.workers.dev';
const NOW = 'https://broker.mesaai.dev';
const config = unstable_readConfig({
  config: fileURLToPath(new URL('../wrangler.toml', import.meta.url)),
});

test('a deploy keeps the old address, which released apps and paired phones have, beside the new one', () => {
  // Wrangler takes the workers.dev address down when a route is named and this is not true.
  expect(config.workers_dev).toBe(true);
  // The old address is made of this name.
  expect(config.name).toBe('mesa-broker');
  expect(config.routes).toEqual([{ pattern: new URL(NOW).host, custom_domain: true }]);
});

test('every vendor has a callback set, at one of the two addresses', () => {
  for (const [source, { env }] of Object.entries(PROVIDERS))
    expect([BEFORE, NOW].map((at) => `${at}/callback/${source}`)).toContain(
      config.vars[env.callback],
    );
});
