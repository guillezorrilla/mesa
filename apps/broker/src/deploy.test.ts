// What a deploy of wrangler.toml does to the broker's addresses, read as wrangler reads it.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { expect, test } from 'vitest';
import { unstable_readConfig } from 'wrangler';
import { PROVIDERS } from './oauth/providers.js';

const BEFORE = 'https://mesa-broker.guillecoto94.workers.dev';
const NOW = 'https://broker.mesaai.dev';
const path = (file: string) => fileURLToPath(new URL(`../${file}`, import.meta.url));
const config = unstable_readConfig({ config: path('wrangler.toml') });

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

test("Mesa's own broker sets no limit, so it has the ones of today", () => {
  expect(Object.keys(config.vars).filter((name) => name.startsWith('SHARE_'))).toEqual([]);
});

test("a company's broker has nothing of Mesa's in it, and every part it needs", () => {
  const company = unstable_readConfig({ config: path('wrangler.company.toml') });
  expect([company.workers_dev, company.routes, company.vars]).toEqual([true, undefined, {}]);
  const text = readFileSync(path('wrangler.company.toml'), 'utf8');
  for (const mesas of [
    'guillecoto94',
    'mesaai.dev',
    ...config.d1_databases.map((d: { database_id: string }) => d.database_id),
  ])
    expect(text).not.toContain(mesas);
  // Under one of these names a deploy to Mesa's account would replace its server or use its database.
  const names = (of: typeof config) => [
    of.name,
    ...of.d1_databases.map((d: { database_name: string }) => d.database_name),
  ];
  expect(names(company).filter((name) => names(config).includes(name))).toEqual([]);
  // The same code runs there: what it needs is what Mesa's has, but for the count of installs.
  expect(company.main).toBe(config.main);
  expect(company.migrations).toEqual(config.migrations);
  expect(company.durable_objects).toEqual(config.durable_objects);
  expect(company.triggers).toEqual(config.triggers);
  expect(company.ratelimits).toEqual(
    config.ratelimits.filter((r: { name: string }) => r.name !== 'INSTALLS_LIMIT'),
  );
  expect(company.d1_databases.map((d: { binding: string }) => d.binding)).toEqual(['SHARES']);
});
