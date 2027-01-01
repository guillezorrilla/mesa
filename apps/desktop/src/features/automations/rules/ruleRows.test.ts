import type { AutomationRun } from '@mesa/core';
import { expect, it } from 'vitest';
import { ruleRows } from './ruleRows';

it('keeps the waits of a bot in one row', () => {
  const run = (id: string, bot: string) =>
    ({
      id,
      rule: { name: `Look again (wait ${id})`, project: 'lantern-cove', when: 'once', bot },
    }) as AutomationRun;
  const rows = ruleRows([], [run('a', 'scout'), run('b', 'scout'), run('c', 'wren')]);
  expect(rows.map(({ rule, runs }) => [rule.name, runs.length])).toEqual([
    ['Waits of scout', 2],
    ['Waits of wren', 1],
  ]);
});
