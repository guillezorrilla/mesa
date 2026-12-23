import type { AgentLimits, PlanLimitWindow } from '@mesa/core';
import { expect, test } from 'vitest';
import { standingLimit } from './agentLimits';

const limit = (kind: string, percent: number, model?: string): PlanLimitWindow => ({
  label: `${kind} ${model ?? ''}`,
  kind,
  window: kind,
  percent,
  ...(model && { model }),
});
/** An agent with `limits`, the fullest its tightest, as `mesa usage limits` answers. */
const agent = (id: string, ...limits: PlanLimitWindow[]): AgentLimits => ({
  agent: id,
  name: id,
  limits,
  tightest: limits
    .filter(({ kind }) => kind !== 'extra-usage')
    .sort((a, b) => b.percent - a.percent)[0],
});
const figure = (of: AgentLimits) => standingLimit(of, 'compact')?.percent;

test.each(['claude', 'codex'])('%s: the 5-hour limit stands, Weekly only at 100 percent', (id) => {
  expect(figure(agent(id, limit('5h', 3), limit('weekly', 11)))).toBe(3);
  expect(figure(agent(id, limit('5h', 3), limit('weekly', 99)))).toBe(3);
  expect(figure(agent(id, limit('5h', 3), limit('weekly', 100)))).toBe(100);
});

test('a model weekly limit and Extra usage do not change the figure', () => {
  const extras = [limit('weekly-model', 100, 'Fable'), limit('extra-usage', 100)];
  expect(figure(agent('claude', ...extras, limit('5h', 3), limit('weekly', 11)))).toBe(3);
  expect(figure(agent('claude', ...extras, limit('weekly', 11)))).toBe(11);
  // One model's own 5-hour window, as Codex has, is not the plan's.
  expect(figure(agent('codex', limit('5h', 90, 'Tide'), limit('5h', 3)))).toBe(3);
});

test('with no 5-hour reading Weekly stands, and with neither the tightest', () => {
  expect(figure(agent('claude', limit('weekly', 11)))).toBe(11);
  expect(figure(agent('claude', limit('weekly-model', 40, 'Fable')))).toBe(40);
  expect(figure({ agent: 'claude', name: 'claude' })).toBeUndefined();
});

test("Antigravity's 5-hour limits are each a model group's, so its tightest stands", () => {
  expect(figure(agent('antigravity', limit('5h', 10), limit('5h', 100)))).toBe(100);
});

test('a Detailed chip is marked by the tightest of the windows it shows', () => {
  const both = agent('claude', limit('5h', 3), limit('weekly', 85));
  expect(standingLimit(both, 'detailed')?.percent).toBe(85);
});
