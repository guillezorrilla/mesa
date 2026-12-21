// @vitest-environment happy-dom
import type { BotAsks, BotPlace } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import { click, envelope, fakePlatform, fill, press, testBotDetail } from '@/lib/testing';
import { button, named, openTab, scout, showPanel } from '../panelTesting';

beforeEach(() => localStorage.clear());

const github: BotPlace = {
  place: 'github',
  name: 'GitHub',
  on: true,
  asks: ['tickets', 'pull-requests'],
  state: 'ready',
  askers: [],
};
const jira: BotPlace = {
  place: 'jira',
  name: 'Jira',
  on: true,
  asks: [],
  state: 'needs-reconnect',
  reason: 'Jira needs a reconnect',
  connect: 'atlassian',
  askers: [],
};

/** The Connectors tab over `first`, which `bots set` changes with `change`. */
async function show(
  first: Partial<BotAsks>,
  answers: Parameters<typeof showPanel>[1] = {},
  platform?: Parameters<typeof showPanel>[2],
) {
  let asks: BotAsks = { ...testBotDetail(scout).asks, ...first };
  const detail = () => envelope(testBotDetail(scout, { asks }));
  const shown = await showPanel(
    {},
    { 'bots show': detail, 'bots set': detail, ...answers },
    platform,
  );
  await openTab('Connectors');
  return {
    ...shown,
    change: (next: Partial<BotAsks>) => {
      asks = { ...asks, ...next };
    },
  };
}
const rows = (name: string) =>
  [...document.querySelectorAll('section')]
    .find((section) => section.querySelector(':scope > h3')?.textContent === name)
    ?.querySelectorAll<HTMLElement>('[data-testid="connector-row"]');

test('each place is a row in the group it is in, and one that cannot ask is a line', async () => {
  const reason = 'Notion has no comments Mesa can read, so nobody can ask from it.';
  const { asked, views, change } = await show(
    {
      places: [
        jira,
        github,
        {
          ...jira,
          place: 'bitbucket',
          name: 'Bitbucket',
          state: 'not-installed',
          reason: 'twg is not installed',
          connect: undefined,
          next: 'brew install twg',
        },
        { ...jira, place: 'notion', name: 'Notion', state: 'cannot', reason, connect: undefined },
      ],
    },
    { 'sources connect': () => envelope({ id: 'atlassian', label: 'Atlassian', connected: true }) },
  );
  expect(rows('Can ask Scout')).toHaveLength(1);
  expect(rows('Can ask Scout')?.[0]?.textContent).toBe('GitHub ConnectedOnly you');
  expect(rows('Not yet')).toHaveLength(3);
  expect(rows('Not yet')?.[0]?.textContent).toContain('Needs a reconnect');
  expect(rows('Not yet')?.[1]?.textContent).toContain('twg is not installed');
  expect(document.body.textContent).toContain(reason);
  await click(button('How to'));
  expect(views).toEqual([{ kind: 'prs-setup', project: 'lantern-cove' }]);
  change({ places: [{ ...jira, state: 'ready', asks: ['tickets'] } as BotPlace, github] });
  await click(button('Reconnect'));
  expect(asked('sources connect')).toEqual([['sources', 'connect', 'atlassian']]);
  expect(rows('Can ask Scout')).toHaveLength(2);
  expect(rows('Not yet')).toHaveLength(1);
});

test('a row unfolds to the words that ask and to who may, each added and removed', async () => {
  const platform = fakePlatform();
  const { asked, change } = await show({ places: [github] }, {}, platform);
  expect(named('How to ask on GitHub')).toBeUndefined();
  await click(button('GitHub'));
  expect(named('How to ask on GitHub')?.textContent).toBe(
    'Label an issue bot:scoutComment on an issue or a pull request: @mesa scout and what you ask',
  );
  await click(named('Copy bot:scout'));
  await click(named('Copy @mesa scout'));
  expect(platform.pasteboard).toEqual(['bot:scout', '@mesa scout']);

  await click(button('Add a person'));
  const field = () => named('Their GitHub login') as HTMLInputElement | undefined;
  await press(field() as HTMLElement, 'Escape');
  expect(field()).toBeUndefined();
  await click(button('Add a person'));
  await fill(field(), '@pebble');
  change({
    askers: ['github:pebble', 'kelp'],
    places: [{ ...github, askers: ['github:pebble', 'kelp'] }],
  });
  await click(button('Add', field()?.form ?? document));
  expect(asked('bots set')).toEqual([['bots', 'set', '--', 'scout', 'askers', 'github:pebble']]);
  expect(field()).toBeUndefined();
  expect(rows('Can ask Scout')?.[0]?.textContent).toContain('3 people');
  expect(named('Remove kelp (in every place)')).toBeDefined();
  await click(named('Remove pebble'));
  expect(asked('bots set')[1]?.slice(-2)).toEqual(['askers', 'kelp']);
});

test('the switch turns one place off, and none works while every ask is off', async () => {
  const { asked, change } = await show({ places: [github] });
  change({ on: false, places: [{ ...github, on: false }] });
  await click(named('Asks from GitHub'));
  expect(asked('bots set')).toEqual([['bots', 'set', '--', 'scout', 'asks.github', 'off']]);
  expect((named('Asks from GitHub') as HTMLButtonElement).disabled).toBe(true);
  change({ on: true, places: [github] });
  await click(button('Turn asks on'));
  expect(asked('bots set')[1]?.slice(-2)).toEqual(['asks', 'on']);
  expect(named('Asks from GitHub')?.getAttribute('aria-checked')).toBe('true');
});

test('a place with one of its two ready says what the other needs, and opens it', async () => {
  const reason = 'lantern-cove follows no GitHub view, so its tickets are not looked at';
  const { views } = await show({
    places: [{ ...github, asks: ['pull-requests'], gap: { state: 'not-followed', reason } }],
  });
  await click(button('GitHub'));
  expect(named('How to ask on GitHub')?.querySelectorAll('li')).toHaveLength(1);
  expect(document.body.textContent).toContain(`Not tickets yet: ${reason}.`);
  await click(button('Follow a view'));
  expect(views).toEqual([{ kind: 'project', name: 'lantern-cove', tab: 'tickets' }]);
});

test('GitHub, for a project with no origin, offers to put it there', async () => {
  const notSignedIn = {
    ...github,
    asks: [],
    state: 'not-connected',
    reason: 'gh is not signed in',
    next: 'gh auth login --web',
  } as BotPlace;
  const { views } = await show(
    { places: [notSignedIn] },
    { 'prs setup': () => envelope([{ project: 'lantern-cove', provider: null }]) },
  );
  await click(button('Put it on GitHub'));
  expect(views).toEqual([{ kind: 'prs-setup', project: 'lantern-cove' }]);
});
