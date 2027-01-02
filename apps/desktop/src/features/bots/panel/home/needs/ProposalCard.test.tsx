// @vitest-environment happy-dom
import type { BotProposal } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import { click, envelope } from '@/lib/testing';
import { button, named, showPanel } from '../../panelTesting';
import { proposalTitle, proposalWords } from './proposalWords';

beforeEach(() => localStorage.clear());

const now = Date.now();
const proposal = (extra: Partial<BotProposal>): BotProposal => ({
  id: 'p1',
  bot: 'scout',
  kind: 'heartbeat',
  from: { heartbeat: { on: false } },
  to: { heartbeat: { on: true, every: '2h' } },
  widens: true,
  reason: 'Three builds were red overnight',
  at: new Date(now).toISOString(),
  expiresAt: new Date(now + 23 * 3_600_000).toISOString(),
  state: 'open',
  summary: 'heartbeat on (2h)',
  stale: false,
  ...extra,
});

test('a proposal that widens is applied only once its tick is on', async () => {
  const { byTestId, asked } = await showPanel(
    {},
    {
      'bots proposals': () => envelope([proposal({})]),
      'bots apply': () => envelope(proposal({ state: 'applied' })),
    },
  );
  expect(byTestId('bot-counts')[0]?.textContent).toContain('1 needs you');
  const card = named('Scout proposes Heartbeat every 2 hours');
  expect(card?.textContent).toContain('expires in 23h');
  // A row at first: what it could then do is read before it can be applied.
  expect(button('Apply', card)).toBeUndefined();
  await click(button('Review', card));
  expect(card?.textContent).toContain('Scout could then start work by itself');
  expect(card?.textContent).toContain('NowHeartbeat offProposedHeartbeat every 2 hoursWhyThree');
  expect((button('Apply', card) as HTMLButtonElement).disabled).toBe(true);
  await click(card?.querySelector<HTMLElement>('[role="checkbox"]') ?? undefined);
  await click(button('Apply', card));
  expect(asked('bots apply')).toEqual([['bots', 'apply', '--widen', '--', 'p1']]);
});

test('one whose title is not the whole change is read before it can be applied', async () => {
  const goal = {
    from: { id: 'g1', text: 'Charts stay right' },
    to: { id: 'g1', text: 'No charts' },
  };
  const { byTestId } = await showPanel(
    {},
    {
      'bots proposals': () =>
        envelope([
          proposal({ kind: 'goal', widens: false, ...goal }),
          proposal({
            id: 'p2',
            kind: 'model',
            widens: false,
            from: { model: null },
            to: { model: 'opus' },
          }),
        ]),
    },
  );
  const card = byTestId('need-card')[0];
  expect(card?.textContent).toContain('a change to the goal "Charts stay right"');
  expect(button('Apply', card)).toBeUndefined();
  await click(button('Review', card));
  expect(card?.textContent).toContain('ProposedNo charts');
  expect((button('Apply', card) as HTMLButtonElement).disabled).toBe(false);
  expect(button('Apply', named('Scout proposes another model, opus'))).toBeDefined();
});

test('a side the bot never had is said, and a model reads as it is written', () => {
  expect(proposalWords('heartbeat', { heartbeat: null })).toBe('Heartbeat off');
  expect(proposalWords('permission-mode', { permissionMode: null })).toBe(
    'Works without asking you.',
  );
  expect(proposalWords('model', { model: null })).toBe('The default');
  expect(proposalWords('model', { model: 'claude-opus-5-5' })).toBe('claude-opus-5-5');
});

test('a settled one is a line for a day: applied with Undo, expired with Ask again', async () => {
  const answeredAt = new Date(now).toISOString();
  const { byTestId, asked } = await showPanel(
    {},
    {
      'bots proposals': () =>
        envelope([
          proposal({ state: 'applied', answeredAt }),
          proposal({ id: 'p2', state: 'expired', answeredAt }),
          proposal({ id: 'p3', state: 'declined', answeredAt }),
          proposal({ id: 'p4', state: 'applied', answeredAt: '2020-01-01T00:00:00.000Z' }),
        ]),
      'bots undo': () => envelope(proposal({ state: 'undone' })),
      'bots ask-again': () => envelope(proposal({})),
    },
  );
  expect(byTestId('settled-proposal')).toHaveLength(2);
  await click(button('Undo'));
  await click(button('Ask again'));
  expect(asked('bots undo')).toEqual([['bots', 'undo', '--', 'p1']]);
  expect(asked('bots ask-again')).toEqual([['bots', 'ask-again', '--', 'p2']]);
});

test('each kind reads in words', () => {
  expect(proposalWords('rule', null)).toBe('No rule');
  expect(proposalWords('model', { model: null })).toBe('The default');
  expect(proposalWords('permission-mode', { permissionMode: 'trust' })).toBe(
    'Works without asking you.',
  );
  expect(proposalWords('check-ins', { weekly: { on: true, weekday: 'friday' } })).toBe(
    'Weekly check-in on Friday',
  );
  expect(
    proposalWords('milestones', { goal: 'g1', milestones: [{ text: 'Fast suite', target: '8' }] }),
  ).toBe('Fast suite, target 8');
});

test('a title says the kind, and a goal by its text, never its id', () => {
  const milestones = proposal({
    kind: 'milestones',
    goalText: 'Keep README.md under 20 lines',
    from: { goal: 'g2', milestones: [] },
    to: { goal: 'g2', milestones: [{ text: 'Trim the intro' }] },
  });
  expect(proposalTitle(milestones)).toBe('a milestone for "Keep README.md under 20 lines"');
  expect(proposalWords('milestones', milestones.from)).toBe(
    'Not there yet: a new milestone, the others stay',
  );
  expect(proposalWords('goal', null)).toBe('No goal');
  expect(
    proposalTitle(proposal({ kind: 'goal', from: null, to: { text: 'Ship the charts' } })),
  ).toBe('a new goal, "Ship the charts"');
  expect(proposalTitle(proposal({ kind: 'rule', from: { name: 'tides' }, to: null }))).toBe(
    'removing the rule tides',
  );
  expect(
    proposalTitle(proposal({ kind: 'model', from: { model: null }, to: { model: 'opus' } })),
  ).toBe('another model, opus');
  expect(proposalTitle(proposal({ kind: 'new-bot', from: null, to: { name: 'gull' } }))).toBe(
    'a new bot, Gull',
  );
});
