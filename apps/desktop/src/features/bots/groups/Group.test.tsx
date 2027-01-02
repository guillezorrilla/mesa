// @vitest-environment happy-dom
import { act } from 'react';
import { beforeEach, expect, test } from 'vitest';
import {
  click,
  deferred,
  envelope,
  fakeBridge,
  fill,
  renderWithMesa,
  testBot,
  testItem,
} from '@/lib/testing';
import type { WorkspaceView } from '@/lib/window/workspaceView';
import { BotDialogs } from '../dialogs/BotDialogs';
import { GroupRows } from '../sidebar/GroupRows';
import { BotsContext, useBots } from '../useBots';
import { GroupScreen } from './GroupScreen';

beforeEach(() => localStorage.clear());

const at = '2026-12-31T09:00:00.000Z';
const GROUP = {
  id: 'g1',
  name: 'Launch crew',
  members: ['scout', 'reef'],
  lead: 'scout',
  rules: 'Use metres',
  open: [{ bot: 'scout', state: 'running', at, session: 'cccccccc' }],
  chat: 'g1',
  chats: [{ id: 'g1', title: null, at: null }],
  replies: 'lead',
  team: false,
  roles: {},
  budgetUsdPerWeek: null,
};
const ITEM = { ...testItem(7, 'Tide chart', { group: 'inProgress' }), bot: 'reef' };
const MESSAGES = [
  { n: 1, at, from: 'person', to: ['everyone'], text: 'Are we ready?' },
  { n: 2, at, from: 'bot', bot: 'reef', text: 'The charts are **built**.', took: 72_000 },
  { n: 3, at, from: 'mesa', text: 'gull did not answer: it is paused' },
  { n: 4, at, from: 'mesa', text: 'tide-lead did not answer: you stopped it' },
];

const DETAIL = {
  ...GROUP,
  messages: MESSAGES,
  more: true,
  items: [ITEM],
  activity: [
    {
      id: 'a1',
      at,
      kind: 'handed',
      by: 'cccccccc',
      who: 'scout',
      fromBot: 'scout',
      bot: 'reef',
      text: 'In metres, please',
      item: { id: ITEM.id, number: 7, title: 'Tide chart' },
    },
  ],
};

async function show(group: object = DETAIL, posted?: Promise<unknown>) {
  const views: WorkspaceView[] = [];
  const { bridge, calls } = fakeBridge({
    'bots list': () => envelope([testBot('scout'), testBot('reef'), testBot('gull')]),
    'bots items': () => envelope(ITEM),
    'bots groups': async ([, , , verb]) => {
      if (verb === 'post') await posted;
      if (verb === 'show') return envelope(group);
      if (verb === 'create') return envelope({ ...GROUP, id: 'g2' });
      if (verb === 'chat') return envelope({ ...GROUP, chat: 'g1~2' });
      if (verb) return envelope({});
      return envelope({
        groups: [{ ...GROUP, lastAt: at, last: { at, chat: 'g1', text: 'Built', bot: 'reef' } }],
      });
    },
  });
  function Screen() {
    const bots = useBots({ sessions: [], navigateLatest: (view) => views.push(view) });
    return (
      <BotsContext value={bots}>
        <button
          type="button"
          data-testid="new-group"
          onClick={() => bots.openDialog({ kind: 'group' })}
        />
        <GroupRows bots={bots} view={{ kind: 'sessions' }} onView={(view) => views.push(view)} />
        <GroupScreen id="g1" />
        <BotDialogs projects={[]} />
      </BotsContext>
    );
  }
  const byTestId = await renderWithMesa(<Screen />, bridge);
  const asked = (verb: string) =>
    calls.filter((args) => args[2] === 'groups' && args[3] === verb).map((args) => args.slice(4));
  return { byTestId, views, asked, calls };
}

const box = () => document.querySelector('[aria-label="Message"]') as HTMLTextAreaElement;
const submit = () => box().form?.querySelector('[type="submit"]') as HTMLButtonElement;

test('each bot answers under its name, what it did on an item is between, and a post goes to whom it names', async () => {
  const { byTestId, views, asked } = await show();
  const said = document.querySelector('[aria-label="Messages"]')?.textContent ?? '';
  for (const part of [
    'To everyone',
    'Reef',
    'worked 1m12s',
    'The charts are built.',
    'Gull did not answer: it is paused. Tide lead: you stopped it',
    'from Scout to Reef',
    'In metres, please',
  ])
    expect(said).toContain(part);
  expect(document.querySelector('[aria-label="At work"]')?.textContent).toContain(
    'Scoutis working',
  );
  await click(document.querySelector('[aria-label="Stop Scout"]') as HTMLElement);
  await click(byTestId('stop-group')[0]);
  expect(asked('stop')).toEqual([
    ['--bot=scout', '--', 'g1'],
    ['--', 'g1'],
  ]);
  const answers = () => byTestId('group-audience')[0]?.textContent;
  expect(answers()).toBe('Scout answers');
  await fill(box(), 'Ship it');
  await click(submit());
  expect(box().value).toBe('');
  await fill(box(), '@everyone ready?');
  expect(answers()).toBe('Everyone answers, Scout last');
  await fill(box(), '');
  await click(document.querySelector('[aria-label="Reply to Reef"]') as HTMLElement);
  expect(box().value).toBe('@reef ');
  await fill(box(), '@reef, @scout which?');
  expect(answers()).toBe('Scout and Reef answer');
  await click(submit());
  expect(asked('post')).toEqual([
    ['--', 'g1', 'Ship it'],
    ['--to=scout,reef', '--', 'g1', '@reef, @scout which?'],
  ]);
  await click(byTestId('sidebar-bot-group')[0]);
  expect(views).toEqual([{ kind: 'bot-group', id: 'g1' }]);
});

test('what is typed while a post is sent stays', async () => {
  const sent = deferred();
  await show(DETAIL, sent.promise);
  await fill(box(), 'Ship it');
  await click(submit());
  await fill(box(), 'And then');
  await act(async () => sent.resolve(undefined));
  expect(box().value).toBe('And then');
});

test('what a bot hands the person is ended from the chat', async () => {
  const needs = [{ kind: 'handed', at, text: 'Ready to merge' }];
  const handed = { ...ITEM, group: 'needsYou', assignee: 'person', needs };
  const { byTestId, calls } = await show({ ...DETAIL, open: [], items: [handed] });
  const card = byTestId('need-card')[0];
  expect(card?.textContent).toContain('Ready to merge');
  const end = [...(card?.querySelectorAll('button') ?? [])].find((b) =>
    b.textContent?.includes('Mark done'),
  );
  await click(end as HTMLElement);
  expect(calls.some((args) => args.slice(2).join(' ').includes('state succeeded'))).toBe(true);
});

test('a group is made of two bots or more, the first leading, and opens', async () => {
  const { byTestId, views, asked } = await show();
  await click(byTestId('new-group')[0]);
  const create = () => byTestId('save-group')[0] as HTMLButtonElement;
  await fill(document.querySelector('#group-name') as HTMLInputElement, 'Tide watch');
  await click(byTestId('member-reef')[0]);
  expect(create().disabled).toBe(true);
  await click(byTestId('member-gull')[0]);
  await click(create());
  expect(asked('create')).toEqual([
    ['--members=reef,gull', '--lead=reef', '--rules=', '--', 'Tide watch'],
  ]);
  expect(views).toEqual([{ kind: 'bot-group', id: 'g2' }]);
  expect(byTestId('group-dialog')).toHaveLength(0);
});

test('with fewer than two bots left nothing can be said', async () => {
  await show({ ...DETAIL, members: ['scout'], open: [], messages: [] });
  expect(box().disabled).toBe(true);
  expect(box().placeholder).toContain('fewer than 2 bots');
});

test('the panel has each bot with its work, and its settings change the group in place', async () => {
  const { byTestId, views, asked } = await show();
  expect(byTestId('group-member-reef')[0]?.textContent).toContain('Reef');
  expect(byTestId('item-row')[0]?.textContent).toContain('Tide chart');
  await click(document.querySelector('[aria-label="Group settings"]') as HTMLElement);
  await click(document.querySelector('[aria-label="Make Reef the lead"]') as HTMLElement);
  await click(document.querySelector('[role="radio"][value="everyone"]') as HTMLElement);
  await click(document.querySelector('[role="radio"][value="shared"]') as HTMLElement);
  expect(asked('set')).toEqual([
    ['--', 'g1', 'lead', 'reef'],
    ['--', 'g1', 'replies', 'everyone'],
    ['--', 'g1', 'budget', '50'],
  ]);
  // Two are the fewest, so neither can be taken out.
  expect(document.querySelector('[aria-label="Take Reef out"]')).toBeNull();
  await click(document.querySelector('[aria-label="New chat"]') as HTMLElement);
  expect(asked('chat')).toEqual([['--', 'g1']]);
  expect(views).toEqual([{ kind: 'bot-group', id: 'g1~2' }]);
});
