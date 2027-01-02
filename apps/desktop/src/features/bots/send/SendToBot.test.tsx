// @vitest-environment happy-dom
import type { HandedWork } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import {
  click,
  envelope,
  failure,
  fakeBridge,
  fill,
  renderWithMesa,
  testBot,
  toastTexts,
} from '@/lib/testing';
import type { WorkspaceView } from '@/lib/window/workspaceView';
import { BotsContext, useBots } from '../useBots';
import type { Given } from './SendToBotDialog';
import { useSendToBot } from './useSendToBot';

beforeEach(() => localStorage.clear());

const LC_12 = { task: 'jira:LC-12', site: 'cloud-1', called: 'LC-12' };

/** Where LC-12 can be sent to one of `bots`. */
async function show(
  bots = [testBot('scout'), testBot('reef')],
  answers = {},
  given: Given = LC_12,
) {
  const views: WorkspaceView[] = [];
  let sent = 0;
  const { bridge, calls } = fakeBridge({ 'bots list': () => envelope(bots), ...answers });
  function Offer() {
    const send = useSendToBot(given, () => sent++);
    return (
      send && (
        <>
          <button type="button" data-testid="offer" onClick={send.open} />
          {send.dialog}
        </>
      )
    );
  }
  function Screen() {
    const value = useBots({ sessions: [], navigateLatest: (view) => views.push(view) });
    return (
      <BotsContext value={value}>
        <Offer />
      </BotsContext>
    );
  }
  const byTestId = await renderWithMesa(<Screen />, bridge);
  const asked = () => calls.filter((args) => args[2] === 'send').map((args) => args.slice(3));
  return { byTestId, views, asked, sent: () => sent };
}

test('a ticket is sent with a note, and the toast opens its chat', async () => {
  const { byTestId, views, asked, sent } = await show(undefined, {
    'bots send': () => envelope({ session: 'cccccccc', title: 'LC-12 Tides' }),
  });
  await click(byTestId('offer')[0]);
  const send = () => byTestId('confirm-send')[0] as HTMLButtonElement;
  expect(send().disabled).toBe(true);
  await click(byTestId('choice-reef')[0]);
  await fill(document.querySelector('#send-note') as HTMLTextAreaElement, 'Start with the tests');
  await click(send());
  const args = ['--site=cloud-1', '--note=Start with the tests', '--', 'reef', 'jira:LC-12'];
  expect(asked()[0]).toEqual(expect.arrayContaining(args));
  expect([byTestId('send-to-bot').length, sent(), views]).toEqual([0, 1, []]);
  expect(toastTexts(byTestId)[0]).toContain('Reef has LC-12 now.');
  await click(byTestId('toast-link')[0]);
  expect(views).toEqual([{ kind: 'session', id: 'cccccccc' }]);
});

test('a paused bot shows and cannot be picked, what was refused is said, and with no bot nothing is offered', async () => {
  const paused = testBot('reef', { paused: { at: '2026-12-15T09:00:00.000Z' } });
  const { byTestId } = await show([testBot('scout'), paused], {
    'bots send': () => failure('Atlassian is not connected', 'not_connected'),
  });
  await click(byTestId('offer')[0]);
  expect((byTestId('choice-reef')[0] as HTMLButtonElement).disabled).toBe(true);
  await click(byTestId('choice-scout')[0]);
  await click(byTestId('confirm-send')[0]);
  expect(byTestId('send-to-bot')[0]?.textContent).toContain('Atlassian is not connected');
});

test('with no bot nothing is offered', async () => {
  expect((await show([])).byTestId('offer')).toHaveLength(0);
});

const TIDES = { task: 'session:aaaaaaaa', called: 'Fix the tides', work: true };
const handed = (asks: boolean): HandedWork => ({
  bot: 'reef',
  project: 'lantern-cove',
  folder: '/w/tides',
  branch: 'fix/tides',
  changed: 6,
  changes: ['a.ts', 'b.ts', 'c.ts', 'd.ts', 'e.ts', 'f.ts'],
  conversation: { session: 'aaaaaaaa', title: 'Fix the tides', agent: 'codex' },
  stops: [{ session: 'aaaaaaaa', title: 'Fix the tides', agent: 'codex', asks, doing: 'working' }],
});
const sends = (asked: string[][]) => asked.filter((args) => !args.includes('--preview'));

test('a session shows what the bot gets, and one at work is stopped only by a button that says so', async () => {
  const { byTestId, asked } = await show(
    undefined,
    {
      'bots send': (args: string[]) =>
        envelope(args.includes('--preview') ? handed(true) : { session: 'cccccccc', title: 'T' }),
    },
    TIDES,
  );
  await click(byTestId('offer')[0]);
  await click(byTestId('choice-reef')[0]);
  const shown = byTestId('handed-work')[0]?.textContent;
  for (const fact of ['fix/tides', '/w/tides', '6 files, not committed', 'and 2 more'])
    expect(shown).toContain(fact);
  expect(shown).toContain('Fix the tides is working');
  expect(sends(asked())).toEqual([]);
  expect(byTestId('confirm-send')[0]?.textContent).toBe('Stop it and send');
  await click(byTestId('confirm-send')[0]);
  expect(sends(asked())[0]).toEqual(
    expect.arrayContaining(['--stop=aaaaaaaa', 'reef', TIDES.task]),
  );
});

test('a session that started to work after the look is asked about, not stopped', async () => {
  const { byTestId, asked } = await show(
    undefined,
    {
      'bots send': (args: string[]) =>
        args.includes('--preview')
          ? envelope(handed(false))
          : failure('Fix the tides is working', 'usage', { work: handed(true) }),
    },
    TIDES,
  );
  await click(byTestId('offer')[0]);
  await click(byTestId('choice-reef')[0]);
  expect(byTestId('confirm-send')[0]?.textContent).toBe('Send');
  await click(byTestId('confirm-send')[0]);
  expect(sends(asked())[0]?.join(' ')).not.toContain('--stop');
  expect(byTestId('send-to-bot')[0]?.textContent).toContain('Send it again to stop it');
  expect(byTestId('confirm-send')[0]?.textContent).toBe('Stop it and send');
});

test('a bot that cannot take a session says why, and nothing can be sent', async () => {
  const { byTestId } = await show(
    undefined,
    { 'bots send': () => failure('Reef only works in tide', 'usage') },
    TIDES,
  );
  await click(byTestId('offer')[0]);
  await click(byTestId('choice-reef')[0]);
  expect(byTestId('send-to-bot')[0]?.textContent).toContain('Reef only works in tide');
  expect((byTestId('confirm-send')[0] as HTMLButtonElement).disabled).toBe(true);
});
