import { expect, test } from 'vitest';
import { groupByStatus, statusOfGroup } from './status-groups.js';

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

test('To Do, In Progress and Done are always groups when asked, each once', () => {
  const t = (status: string, category: string) => ({ status, category });
  const named = (of: Parameters<typeof groupByStatus>[0]) =>
    groupByStatus(of, true).map((g) => [g.status, g.rows.length]);
  expect(named([])).toEqual([
    ['To Do', 0],
    ['In Progress', 0],
    ['Done', 0],
  ]);
  expect(named([t('Todo', 'new'), t('in progress', 'indeterminate'), t('Closed', 'done')])).toEqual(
    [
      ['To Do', 1],
      ['In Progress', 1],
      ['Closed', 1],
      ['Done', 0],
    ],
  );
});

test('a main status filed under another category is one group', () => {
  const groups = groupByStatus([{ status: 'to do', category: 'indeterminate' }], true);
  expect(groups.map((g) => g.id)).toEqual([
    'indeterminate:inprogress',
    'indeterminate:todo',
    'done:done',
  ]);
});

test("a group stands for its tracker's own status of it, never a canceled one", () => {
  const s = (name: string, category: string) => ({ name, category });
  const own = (status: string, category: string, from: string, to: ReturnType<typeof s>[]) =>
    statusOfGroup({ status, category }, from, to)?.name;
  const linear = [
    s('Backlog', 'new'),
    s('Todo', 'new'),
    s('In Review', 'indeterminate'),
    s('Canceled', 'done'),
    s('Shipped', 'done'),
  ];
  expect(own('To Do', 'new', 'indeterminate', linear)).toBe('Todo');
  expect(own('Done', 'done', 'new', linear)).toBe('Shipped');
  expect(own('Done', 'done', 'new', [s('Closed', 'done')])).toBe('Closed');
  expect(own('Done', 'done', 'new', [s('Canceled', 'done')])).toBeUndefined();
  expect(own('To Do', 'new', 'indeterminate', [s('Closed', 'done')])).toBeUndefined();
  expect(own('To Do', 'new', 'done', [s('Backlog', 'new'), s('Ready', 'new')])).toBe('Ready');
  // A ClickUp custom status, in another category under the same name.
  const clickup = [s('backlog', 'new'), s('to do', 'indeterminate')];
  expect(own('To Do', 'new', 'done', clickup)).toBe('to do');
  // One already in the category moves within it only by name, as does any other group's.
  expect(own('In Progress', 'indeterminate', 'indeterminate', linear)).toBeUndefined();
  expect(own('Blocked', 'indeterminate', 'new', linear)).toBeUndefined();
});
