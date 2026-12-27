// @vitest-environment happy-dom
import { expect, test } from 'vitest';
import {
  button,
  click,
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
  let revisions = 'a,b,c';
  const { bridge, calls } = fakeBridge({
    'merge preview': (args) =>
      envelope({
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
          ? { ok: false, errors: ['incompatible API'], log: '/checks/test.log' }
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
  revisions = 'd,b,c';
  await click(labelled('Refresh revisions'));
  expect(document.body.textContent).toContain('Stale preview');
  expect(button('Run approved check')).toBeUndefined();
});
