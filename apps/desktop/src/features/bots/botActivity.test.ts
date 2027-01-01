import type { Bot } from '@mesa/core';
import { expect, test } from 'vitest';
import { managedRow, testBot } from '@/lib/testing';
import { botActivity } from './botActivity';

const bot = testBot('scout');
const NOW = Date.parse('2026-12-15T12:00:00.000Z');
const ago = (minutes: number) => new Date(NOW - minutes * 60_000).toISOString();
type State = 'working' | 'idle' | 'failed' | 'done' | 'waiting-question';
type Extra = Parameters<typeof managedRow>[1];
const in_ = (state: State, minutes: number) => ({
  lastState: { state, confidence: 1, at: ago(minutes), source: 'hook' as const },
});
const home = (extra: Extra = {}) =>
  managedRow('aaaaaaaa', { bot: 'scout', home: true, ...in_('idle', 30), ...extra });
const worker = (id: string, extra: Extra = {}) =>
  managedRow(id, {
    bot: 'scout',
    parent: 'aaaaaaaa',
    parentNow: 'aaaaaaaa',
    goal: 'Fix the tide clock',
    ...in_('working', 5),
    ...extra,
  });
test('resuming an older investigation does not displace the latest run', () => {
  const check = (id: string, run: string, minutes: number) =>
    worker(id, { startedAt: ago(minutes), automation: { rule: 'build', run } });
  const newest = check('cccccccc', '02', 10);
  const older = check('bbbbbbbb', '01', 2);
  expect(botActivity(bot, [newest, older], NOW).checks).toEqual([newest]);
});

test('a check that could not do its work is said until the chat or the next check answers', () => {
  const check = (id: string, run: string, checked: object) =>
    worker(id, {
      ...in_('idle', 20),
      sleeping: { at: ago(5) },
      automation: { rule: 'build', run },
      checked: { at: ago(20), text: 'Read 4 builds', ...checked },
    });
  const blocked = check('bbbbbbbb', '01', { blocked: 'Jenkins: sign in' });
  expect(of([home(), blocked])).toEqual(['failed', 'build: Could not read Jenkins: sign in', 0]);
  const reply = { text: 'Signed in.', at: ago(10) };
  expect(of([home({ lastReply: reply }), blocked])[0]).toBe('idle');
  expect(of([home(), blocked, check('cccccccc', '02', {})])[0]).toBe('idle');
  expect(of([home(), blocked], { monitors: [] })[0]).toBe('idle');
});

test('what rests stays listed past the hour, without what waits to start, asks or was resumed', () => {
  const rows = [
    home(),
    worker('bbbbbbbb', { ...in_('done', 300), endedAt: ago(300) }),
    worker('cccccccc', in_('idle', 10)),
    worker('dddddddd', {
      lastState: { state: 'queued', confidence: 1, at: ago(1), source: 'hook' },
    }),
    worker('eeeeeeee', in_('waiting-question', 1)),
    worker('ffffffff', { ...in_('done', 5), endedAt: ago(5), resumedBy: 'gggggggg' }),
    worker('gggggggg'),
  ];
  expect(botActivity(bot, rows, NOW).rested.map(({ id }) => id)).toEqual(['cccccccc', 'bbbbbbbb']);
});

const said = { text: 'The flaky test is fixed.\nMore below.', at: ago(20) };
const failedReport = (minutes: number) => ({
  report: { kind: 'failed' as const, message: 'No tide data.', at: ago(minutes) },
});
const of = (rows: ReturnType<typeof managedRow>[], extra: Partial<Bot> = {}) => {
  const { state, line, working } = botActivity({ ...bot, ...extra }, rows, NOW);
  return [state, line, working];
};

test('a bot says what presses most: you, its workers, what failed, its pause, else its last words', () => {
  const asks = worker('cccccccc', in_('waiting-question', 1));
  const broke = worker('dddddddd', { ...in_('idle', 2), ...failedReport(2) });
  expect(of([home(), worker('bbbbbbbb'), asks, broke])).toEqual(['needs-you', '1 needs you', 1]);
  expect(of([home(), worker('bbbbbbbb'), broke])).toEqual(['working', '1 working', 1]);
  expect(of([home(in_('working', 1))])).toEqual(['working', 'Working', 0]);
  expect(of([home(), broke])).toEqual(['failed', 'Failed: Fix the tide clock', 0]);
  expect(of([home({ lastReply: said })], { paused: { at: ago(3 * 24 * 60) } })).toEqual([
    'paused',
    'Paused since Saturday',
    0,
  ]);
  expect(of([home({ lastReply: said })])).toEqual(['idle', 'The flaky test is fixed.', 0]);
  expect(of([])).toEqual(['idle', 'Not started yet', 0]);
  const slack = { channel: 'C0COVE', thread: '1.1' };
  const thread = { bot: 'scout', slack, name: 'Slack: Wren', ...in_('failed', 1) };
  expect(of([home({ lastReply: said }), managedRow('eeeeeeee', thread)])).toEqual([
    'failed',
    'Failed: Slack: Wren',
    0,
  ]);
});

test('what waits on the person counts once, and a pause is said beside it', () => {
  const asks = worker('cccccccc', in_('waiting-question', 1));
  const waits = (count: number, sessions: string[]) => ({ needsYou: { count, sessions } });
  expect(of([home(), asks], waits(1, ['cccccccc']))[1]).toBe('1 needs you');
  expect(of([home(), asks], waits(1, []))[1]).toBe('2 need you');
  const paused = { paused: { at: ago(60) } };
  expect(of([home()], { ...waits(1, []), ...paused })).toEqual([
    'needs-you',
    '1 needs you, paused',
    0,
  ]);
});

test('a Codex bot at rest whose words no hook brought says why', () => {
  expect(of([home({ agent: 'codex' })])[1]).toContain("trust Mesa's hooks");
  expect(of([home({ agent: 'codex', lastReply: said })])[1]).toBe('The flaky test is fixed.');
});

test('a failure its chat has answered since is no longer news', () => {
  const broke = worker('dddddddd', { ...in_('idle', 40), ...failedReport(40) });
  expect(of([home({ lastReply: said }), broke])).toEqual(['idle', 'The flaky test is fixed.', 0]);
});

test('a Slack thread is no worker and no Home, and one resumed shows once', () => {
  const thread = (id: string, startedAt: string, extra: Extra = {}) =>
    managedRow(id, {
      bot: 'scout',
      slack: { channel: 'C0COVE', thread: '1.1' },
      startedAt,
      ...in_('working', 1),
      ...extra,
    });
  const rows = [home(), thread('eeeeeeee', ago(90)), thread('ffffffff', ago(60))];
  const activity = botActivity(bot, rows, NOW);
  expect(activity).toMatchObject({ home: { id: 'aaaaaaaa' }, workers: [], line: '1 working' });
  expect(activity.threads.map((row) => row.id)).toEqual(['ffffffff']);
  const asleep = thread('ffffffff', ago(600), {
    ...in_('idle', 300),
    alive: false,
    sleeping: { at: ago(240) },
  });
  expect(botActivity(bot, [home(), asleep], NOW).threads).toEqual([]);
});

test('a separate chat is no worker and no Home, and a closed or continued one is out of sight', () => {
  const chat = (id: string, extra: Extra = {}) =>
    managedRow(id, { bot: 'scout', botChat: true, name: 'Boats', ...in_('working', 1), ...extra });
  const rows = [
    home(),
    chat('cccccccc', { ...in_('idle', 9), sleeping: { at: ago(8), closed: true } }),
    chat('dddddddd', { ...in_('done', 9), endedAt: ago(8), resumedBy: 'eeeeeeee' }),
    // The one it went on in is archived, so it is not here.
    chat('ffffffff', { ...in_('idle', 9), resumedBy: 'abababab' }),
    chat('acacacac', {
      ...in_('idle', 9),
      events: [{ type: 'handoff', at: ago(9), to: 'adadadad', note: 'acacacac.md' }],
    }),
    chat('eeeeeeee', { resumedFrom: 'dddddddd' }),
  ];
  const activity = botActivity(bot, rows, NOW);
  expect(activity).toMatchObject({ home: { id: 'aaaaaaaa' }, workers: [], line: '1 working' });
  expect(activity.chats.map(({ id }) => id)).toEqual(['eeeeeeee']);
});

test('a worker that finished stays for an hour, and another bot has none of it', () => {
  const finished = { alive: false, endedAt: ago(1) };
  const rows = [
    home(),
    worker('bbbbbbbb', { ...in_('done', 50), ...finished }),
    worker('cccccccc', { ...in_('done', 70), ...finished }),
  ];
  expect(botActivity(bot, rows, NOW).workers.map((row) => row.id)).toEqual(['bbbbbbbb']);
  expect(botActivity(bot, rows, NOW).lastAt).toBe(ago(30));
  expect(botActivity({ ...bot, name: 'tide' }, rows, NOW)).toMatchObject({
    workers: [],
    state: 'idle',
  });
});
