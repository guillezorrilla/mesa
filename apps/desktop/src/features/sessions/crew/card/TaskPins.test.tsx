// @vitest-environment happy-dom
import { expect, test } from 'vitest';
import { choose, click, envelope, fakeBridge, renderWithMesa } from '@/lib/testing';
import { TaskPins } from './TaskPins';

test('Crew shows the current decision, its scope and source, and unpins even an unavailable note', async () => {
  const path = 'wiki/decisions/units.md';
  const project = 'lantern-cove';
  const task = {
    id: 't-chart',
    spec: 'Chart the bay',
    coordinator: 'aaaaaaaa',
    state: 'ready' as const,
    graph: 'bay',
    deps: [],
    createdAt: '2026-01-01T00:00:00.000Z',
  };
  let pinned = false;
  let changed = false;
  const { bridge, calls } = fakeBridge({
    'vault list': () => envelope({ items: [{ path, project, kind: 'markdown' }] }),
    'tasks pins': (args) => {
      if (args.includes('--pin')) pinned = true;
      if (args.includes('--unpin')) pinned = false;
      return envelope({
        project,
        pins: pinned
          ? [changed ? { path, warning: 'Decision superseded' } : { path, text: 'Use metres' }]
          : [],
      });
    },
  });
  await renderWithMesa(<TaskPins task={task} />, bridge);
  const find = (selector: string) => document.querySelector<HTMLElement>(selector) ?? undefined;
  await click(find('button[aria-expanded]'));
  await choose(find('select'), path);
  expect(document.body.textContent).toContain(project);
  expect(document.body.textContent).toContain(path);
  expect(document.body.textContent).toContain('Use metres');
  changed = true;
  await click(find('[aria-label="Refresh decisions"]'));
  expect(document.body.textContent).toContain('Decision superseded');
  expect(document.body.textContent).not.toContain('Use metres');
  await click(find(`[aria-label="Unpin ${path}"]`));
  expect(document.body.textContent).not.toContain('Decision superseded');
  for (const flag of ['--pin', '--unpin'])
    expect(calls).toContainEqual(['--json', 'tasks', 'pins', flag, path, '--', task.id]);
});
