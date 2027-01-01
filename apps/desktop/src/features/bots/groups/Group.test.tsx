// @vitest-environment happy-dom
import { beforeEach, expect, test } from 'vitest';
import { click, envelope, fakeBridge, fill, renderWithMesa, testBot } from '@/lib/testing';
import type { WorkspaceView } from '@/lib/window/workspaceView';
import { BotDialogs } from '../BotDialogs';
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
};
const MESSAGES = [
  { n: 1, at, from: 'person', to: 'everyone', text: 'Are we ready?' },
  { n: 2, at, from: 'bot', bot: 'reef', text: 'The charts are **built**.', took: 72_000 },
  { n: 3, at, from: 'mesa', text: 'gull did not answer: it is paused' },
];

async function show(group: object = { ...GROUP, messages: MESSAGES }) {
  const views: WorkspaceView[] = [];
  const { bridge, calls } = fakeBridge({
    'bots list': () => envelope([testBot('scout'), testBot('reef'), testBot('gull')]),
    'bots groups': ([, , , verb]) => {
      if (verb === 'show') return envelope(group);
      if (verb === 'create') return envelope({ ...GROUP, id: 'g2' });
      if (verb) return envelope({});
      return envelope({ groups: [{ ...GROUP, lastAt: at }] });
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
        <GroupRows view={{ kind: 'sessions' }} onView={(view) => views.push(view)} />
        <GroupScreen id="g1" />
        <BotDialogs projects={[]} />
      </BotsContext>
    );
  }
  const byTestId = await renderWithMesa(<Screen />, bridge);
  const asked = (verb: string) =>
    calls.filter((args) => args[2] === 'groups' && args[3] === verb).map((args) => args.slice(4));
  return { byTestId, views, asked };
}

const box = () => document.querySelector('[aria-label="Message"]') as HTMLTextAreaElement;
const submit = () => box().form?.querySelector('[type="submit"]') as HTMLButtonElement;

test('each bot answers under its name with how long it worked, and a post goes to whom is picked', async () => {
  const { byTestId, views, asked } = await show();
  const said = document.querySelector('[aria-label="Messages"]')?.textContent ?? '';
  for (const part of [
    'To everyone',
    'Reef',
    'worked 1m12s',
    'The charts are built.',
    'gull did not',
  ])
    expect(said).toContain(part);
  expect(document.querySelector('[aria-label="At work"]')?.textContent).toContain(
    'Scout is working',
  );
  await fill(box(), 'Ship it');
  await click(submit());
  expect(asked('post')).toEqual([['--', 'g1', 'Ship it']]);
  expect(box().value).toBe('');
  await click(byTestId('stop-group')[0]);
  expect(asked('stop')).toEqual([['--', 'g1']]);
  await click(byTestId('sidebar-group')[0]);
  expect(views).toEqual([{ kind: 'bot-group', id: 'g1' }]);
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
  await show({ ...GROUP, members: ['scout'], open: [], messages: [] });
  expect(box().disabled).toBe(true);
  expect(box().placeholder).toContain('fewer than 2 bots');
});
