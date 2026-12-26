// @vitest-environment happy-dom
import type { BotGoal } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import { click, envelope, failure, fill } from '@/lib/testing';
import { button, named, openTab, showPanel } from '../panelTesting';

beforeEach(() => localStorage.clear());

const AT = '2026-12-15T09:00:00.000Z';
const green: BotGoal = {
  id: 'g1',
  text: 'CI on main stays green',
  state: 'active',
  createdAt: AT,
  milestones: [
    {
      id: 'm1',
      text: 'Green days in a row',
      state: 'active',
      measure: 'days since a red build',
      target: '14 days',
      readings: [
        { at: AT, value: '3' },
        { at: AT, value: '7' },
      ],
    },
  ],
};
const flaky: BotGoal = { id: 'g2', text: 'No flaky test', state: 'active', milestones: [] };
const old: BotGoal = { id: 'g3', text: 'Docs are current', state: 'paused', milestones: [] };
const reports = [1, 2, 3, 4].map((n) => ({
  path: `bots/scout/reports/${n}.md`,
  title: `Report ${n}`,
  created: AT,
}));

async function goals(answers: Parameters<typeof showPanel>[1] = {}) {
  const shown = await showPanel(
    { detail: { goals: [green, flaky, old] } },
    { 'bots reports': () => envelope(reports), ...answers },
  );
  await openTab('Goals');
  return shown;
}

test('the first goal is a card with its readings and reports, the next a line, the rest folded', async () => {
  const { views } = await goals();
  const card = named('CI on main stays green');
  expect(card?.textContent).toContain('7 of 14 days');
  expect(card?.textContent).toContain('Measured by days since a red build');
  expect(
    named('Readings 3, 7, target 14')?.querySelector('[data-testid="target-line"]'),
  ).not.toBeNull();
  expect(card?.querySelectorAll('[aria-label="Reports"] li')).toHaveLength(3);
  await click(button('Report 2'));
  expect(views).toEqual([{ kind: 'vault', path: 'bots/scout/reports/2.md' }]);
  await click(button('Show all 4 reports'));
  expect(card?.querySelectorAll('[aria-label="Reports"] li')).toHaveLength(4);
  expect(button('No flaky test')?.getAttribute('aria-expanded')).toBe('false');
  expect(document.body.textContent).not.toContain('Docs are current');
  await click(button('Done and paused'));
  expect(named('Resume Docs are current')).toBeDefined();
});

test('one Save edits the goal, a milestone, pauses it and adds another', async () => {
  const milestone = green.milestones[0];
  const { asked } = await goals({
    'bots goals': () => envelope({ bot: 'scout', goal: green }),
    'bots milestones': () => envelope({ bot: 'scout', goal: 'g1', milestone }),
  });
  await click(named('CI on main stays green menu'));
  await click(button('Edit', document.querySelector('[role="menu"]') ?? document));
  const form = named('Edit CI on main stays green');
  await fill(form?.querySelector('textarea'), 'CI stays green');
  await fill(
    form?.querySelector<HTMLInputElement>('[aria-label="Milestone 1: target"]'),
    '21 days',
  );
  await click(named('Milestone 1 menu'));
  await click(button('Pause', document.querySelector('[role="menu"]') ?? document));
  expect(form?.textContent).toContain('Will be paused');
  await click(button('Add a milestone', form));
  expect((button('Save goal', form) as HTMLButtonElement).disabled).toBe(true);
  await fill(
    form?.querySelector<HTMLInputElement>('[aria-label="Milestone 2: what is to be reached"]'),
    'Fast',
  );
  await fill(
    form?.querySelector<HTMLInputElement>('[aria-label="Milestone 2: what is counted"]'),
    'minutes',
  );
  await click(button('Save goal', form));
  expect(asked('bots goals')).toEqual([
    ['bots', 'goals', 'edit', '--', 'scout', 'g1', 'CI stays green'],
  ]);
  expect(asked('bots milestones').map((args) => args[2])).toEqual(['edit', 'pause', 'add']);
  expect(asked('bots milestones')[0]).toContain('--target=21 days');
  expect(named('Edit CI on main stays green')).toBeUndefined();
});

test('a refused change keeps the form with what is left to save', async () => {
  let refuse = true;
  const { asked } = await goals({
    'bots goals': () => envelope({ bot: 'scout', goal: green }),
    'bots milestones': () =>
      refuse ? failure('too long', 'usage') : envelope({ milestone: green.milestones[0] }),
  });
  await click(named('CI on main stays green menu'));
  await click(button('Edit', document.querySelector('[role="menu"]') ?? document));
  const form = named('Edit CI on main stays green');
  await fill(form?.querySelector('textarea'), 'CI stays green');
  await fill(form?.querySelector<HTMLInputElement>('[aria-label="Milestone 1: target"]'), '21');
  await click(button('Save goal', form));
  expect(named('Edit CI on main stays green')).toBeDefined();
  refuse = false;
  await click(button('Save goal', form));
  expect(asked('bots goals')).toHaveLength(1);
  expect(named('Edit CI on main stays green')).toBeUndefined();
});

test('removing a goal asks first and says what goes', async () => {
  const { byTestId, asked } = await goals({ 'bots goals': () => envelope({ bot: 'scout' }) });
  await click(named('CI on main stays green menu'));
  await click(button('Remove', document.querySelector('[role="menu"]') ?? document));
  expect(byTestId('remove-goal-dialog')[0]?.textContent).toContain(
    '1 milestone and their 2 readings are deleted',
  );
  expect(asked('bots goals')).toEqual([]);
  await click(byTestId('remove-goal')[0]);
  expect(asked('bots goals')).toEqual([['bots', 'goals', 'remove', '--', 'scout', 'g1']]);
});
