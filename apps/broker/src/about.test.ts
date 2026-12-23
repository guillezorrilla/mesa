import { expect, test } from 'vitest';
import { handle } from './broker.js';
import { BROKER, sharesBroker, vendor } from './broker-harness.js';

test('a broker says which of its parts are set up, and no value of a secret', async () => {
  const bare = await handle(new Request(`${BROKER}/about`), {}, vendor().upstream);
  expect(await bare.json()).toEqual({
    broker: 'mesa',
    sources: [],
    shareMaxBytes: null,
    phone: false,
  });
  const { send } = await sharesBroker({
    SHARE_MAX_KB: '700',
    GITHUB_CLIENT_ID: 'github-client',
    GITHUB_CLIENT_SECRET: 'github-secret',
    // Half set up is not set up.
    LINEAR_CLIENT_ID: 'linear-client',
  });
  const answer = await send('GET', '/about');
  const said = await answer.text();
  expect(JSON.parse(said)).toMatchObject({ sources: ['github'], shareMaxBytes: 700_000 });
  expect(said).not.toMatch(/github-(client|secret)/);
  const off = await send('GET', '/about', { env: { SHARING: 'off' } });
  expect(await off.json()).toMatchObject({ shareMaxBytes: null });
});
