// @vitest-environment happy-dom
import type { BotApps } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import { click, deferred, envelope, failure, fill } from '@/lib/testing';
import { settled } from '../../../botsFixture';
import { button, named, openPage, panel, showPanel } from '../../panelTesting';

beforeEach(() => localStorage.clear());

const apps: BotApps = {
  bot: 'scout',
  agent: 'claude',
  apps: [
    {
      name: 'Harbour Mail',
      on: true,
      signedIn: false,
      servers: [{ name: 'claude.ai Harbour Mail', from: 'connector' }],
      fixed: null,
    },
    { name: 'lamp', on: false, signedIn: null, servers: [], fixed: null },
    {
      name: 'tide-desk',
      on: true,
      signedIn: null,
      servers: [{ name: 'tide-desk', from: 'user' }],
      fixed: null,
    },
  ],
  problem: null,
  waiting: [],
};
const toggle = (name: string) => document.getElementById(`bot-app-${name}`) ?? undefined;

test('each app says where it is from and its sign-in, and a switch keeps it from the bot', async () => {
  let shown = apps;
  const saved = deferred();
  const { asked } = await showPanel(
    {},
    {
      'bots apps': async (args) => {
        if (args.some((arg) => arg.startsWith('--off='))) {
          await saved.promise;
          const off = (app: BotApps['apps'][number]) =>
            app.name === 'tide-desk' ? { ...app, on: false } : app;
          shown = { ...apps, apps: apps.apps.map(off), waiting: ['aaaaaaaa'] };
        }
        return envelope(shown);
      },
    },
  );
  await openPage('Apps');
  expect(panel()?.textContent).toContain('2 of 3 on');
  const row = (group: string) => named(group)?.querySelector('li')?.textContent;
  expect(row('Needs sign-in')).toBe('Harbour MailConnector of your account');
  expect(row('Your own servers')).toBe('tide-deskYour MCP server');
  expect(toggle('lamp')).toBeDefined();
  expect(toggle('lamp')?.getAttribute('aria-checked')).toBe('false');
  await click(toggle('tide-desk'));
  // At once, before it is saved.
  expect(toggle('tide-desk')?.getAttribute('aria-checked')).toBe('false');
  // And no other until then, as it would be dropped.
  expect(toggle('Harbour Mail')?.hasAttribute('disabled')).toBe(true);
  saved.resolve(envelope({}));
  await settled();
  expect(asked('bots apps').filter((args) => args.length > 4)).toEqual([
    ['bots', 'apps', '--off=tide-desk', '--', 'scout'],
  ]);
  expect(toggle('tide-desk')?.getAttribute('aria-checked')).toBe('false');
  expect(panel()?.textContent).toContain('1 running session keeps what it started with');
});

test('a group or all are turned in one change, a search finds one, and a bare id is said to be one', async () => {
  const id = '3f1c9a52-7d8e-4b60-9a11-5c2e8f7d6b90';
  const connector = (name: string): BotApps['apps'][number] => ({
    name,
    on: true,
    signedIn: true,
    servers: [{ name, from: 'connector' }],
    fixed: null,
  });
  const many = ['Chart Store', 'Pier Calendar', 'Beacon', id].map(connector);
  const { asked } = await showPanel(
    {},
    { 'bots apps': () => envelope({ ...apps, apps: [...apps.apps, ...many] }) },
  );
  await openPage('Apps');
  expect(named('Signed in')?.textContent).toContain('App with no name');
  expect(named('Signed in')?.textContent).toContain(`known only by its id ${id}`);
  await click(named('Turn off Signed in'));
  await settled();
  await click(named('Turn on all apps'));
  await settled();
  const sent = asked('bots apps').filter((args) => args.length > 4);
  expect(sent).toEqual([
    ['bots', 'apps', ...many.map(({ name }) => `--off=${name}`), '--', 'scout'],
    ['bots', 'apps', '--on=lamp', '--', 'scout'],
  ]);
  await fill(named('Search apps') as HTMLInputElement, 'pier');
  expect([...(panel()?.querySelectorAll('li') ?? [])].map((row) => row.textContent)).toEqual([
    'Pier CalendarConnector of your account',
  ]);
});

test('an app that cannot be kept from the bot has no switch, and says why', async () => {
  const fixed = "reef is in the project's own .agents folder";
  const reef = { name: 'reef', on: true, signedIn: null, servers: [], fixed };
  const held = { ...apps, agent: 'antigravity', apps: [...apps.apps, reef] };
  await showPanel({}, { 'bots apps': () => envelope(held) });
  await openPage('Apps');
  expect(panel()?.textContent).toContain(`Cannot be turned off: ${fixed}.`);
  expect(toggle('reef')).toBeUndefined();
  expect(toggle('tide-desk')).toBeDefined();
});

test('a read that failed is said, and can be tried again', async () => {
  await showPanel({}, { 'bots apps': () => failure('no project named lantern-cove') });
  await openPage('Apps');
  expect(panel()?.textContent).toContain('no project named lantern-cove');
  expect(button('Try again', panel())).toBeDefined();
});
