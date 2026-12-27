// @vitest-environment happy-dom
import { act } from 'react';
import { expect, test } from 'vitest';
import {
  button,
  click,
  deferred,
  envelope,
  fakeBridge,
  labelled,
  managedRow,
  renderWithMesa,
} from '@/lib/testing';
import { MergePreviewPanel } from './MergePreviewPanel';

test('Crew only checks an explicit preview and retires the result when the target moves', async () => {
  const workers = ['north', 'south'].map((id) => ({
    ...managedRow(id),
    branch: id,
    project: 'harbor',
  }));
  workers.push({
    ...managedRow('shell', { agent: 'terminal', kind: 'terminal' }),
    branch: 'main',
    project: 'harbor',
  });
  workers.push({
    ...managedRow('previous', {
      takenOver: [{ project: 'harbor', worktree: '/north', holder: 'north' }],
    }),
    branch: 'north',
    project: 'harbor',
  });
  const waiting = deferred();
  let hold = false;
  let revisions = 'a,b,c';
  const { bridge, calls } = fakeBridge({
    'merge preview': (args) =>
      hold && args.includes('--id')
        ? waiting.promise
        : envelope({
            project: 'harbor',
            revisions,
            stale: false,
            heads: ['main', 'north', 'south'].map((id, i) => ({
              id,
              branch: id,
              oid: revisions.split(',')[i],
              skipped: [],
            })),
            overlaps: [{ path: 'routes', workers: ['north', 'south'] }],
            clean: args.includes('--inspect') ? undefined : true,
            check: args.includes('--check')
              ? {
                  ok: false,
                  exitCode: 1,
                  command: 'verify',
                  durationMs: 10,
                  more: 0,
                  errors: ['incompatible API'],
                  log: '/checks/test.log',
                }
              : undefined,
          }),
  });
  await renderWithMesa(<MergePreviewPanel parent="coordinator" workers={workers} />, bridge);
  await click(button('Merge preview'));
  expect(document.body.textContent).toContain('routes - north, south');
  expect(calls).toEqual([
    ['--json', 'merge', 'preview', '--inspect', '--', 'coordinator', 'harbor', 'north', 'south'],
  ]);
  await click(button('Preview merge'));
  expect(calls.some((args) => args.includes('--check'))).toBe(false);
  await click(button('Run approved check'));
  expect(calls.filter((args) => args.includes('--check'))).toEqual([
    expect.arrayContaining(['--expect', 'a,b,c']),
  ]);
  expect(document.body.textContent).toContain('Combined check failed');
  expect(document.body.textContent).toContain('exited 1');
  revisions = 'd,b,c';
  await click(labelled('Refresh revisions'));
  expect(document.body.textContent).toContain('Stale preview');
  expect(button('Run approved check')).toBeUndefined();
  hold = true;
  await click(button('Preview merge'));
  const id = calls.at(-1)?.[4];
  await click(button('Merge preview'));
  expect(calls.at(-1)).toEqual([
    '--json',
    'merge',
    'preview',
    '--cancel',
    id,
    '--',
    'coordinator',
    'harbor',
  ]);
  const count = calls.length;
  await act(async () => waiting.resolve(envelope({})));
  expect(calls).toHaveLength(count);
});
