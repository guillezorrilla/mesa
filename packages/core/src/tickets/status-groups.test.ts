import { expect, test } from 'vitest';
import { groupByStatus } from './status-groups.js';

test('tickets group by status name: to do first, done last, a nameless one under its category', () => {
  const t = (key: string, status: string, category: string) => ({ key, status, category });
  const groups = groupByStatus([
    t('A', 'Merged', 'done'),
    t('B', 'Ready', 'indeterminate'),
    t('C', 'To Do', 'new'),
    t('D', 'In Progress', 'indeterminate'),
    t('E', 'ready', 'indeterminate'),
    t('F', '', 'new'),
    t('G', 'Odd', 'later'),
  ]);
  expect(groups.map((g) => [g.status, g.rows.map((r) => r.key).join('')])).toEqual([
    ['To Do', 'CF'],
    ['In Progress', 'D'],
    ['Ready', 'BE'],
    ['Merged', 'A'],
    ['Odd', 'G'],
  ]);
});

test('one status that trackers write apart is one group, named the same whichever ticket comes first', () => {
  const t = (status: string, category: string) => ({ status, category });
  const tickets = [
    t('Todo', 'new'),
    t('To Do', 'new'),
    t('Open', 'new'),
    t('in-progress', 'indeterminate'),
    t('In Progress', 'indeterminate'),
    t('in_progress', 'indeterminate'),
    t('To Do', 'later'),
  ];
  const named = (of: typeof tickets) => groupByStatus(of).map((g) => [g.status, g.rows.length]);
  expect(named(tickets)).toEqual([
    ['Open', 1],
    ['To Do', 2],
    ['In Progress', 3],
    ['To Do', 1],
  ]);
  expect(named([...tickets].reverse())).toEqual(named(tickets));
});
