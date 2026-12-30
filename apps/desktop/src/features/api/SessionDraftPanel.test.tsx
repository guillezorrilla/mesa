// @vitest-environment happy-dom
import { expect, test, vi } from 'vitest';
import { attached, click, envelope, fakeBridge, renderWithMesa } from '@/lib/testing';
import { SessionDraftPanel } from './SessionDraftPanel';
import { OpenSessionDraft } from './sessionDraft';

test('changed specifications open independent drafts from the session checkout without sending or saving', async () => {
  const open = vi.fn();
  const definition = 'openapi: 3.0.0';
  const { bridge, calls } = fakeBridge({
    'files read': () => envelope({ text: definition, revision: 'r1' }),
    'api import': (_, input) => {
      expect(input).toBe(definition);
      return envelope({
        collections: [{ id: 'c', requests: [{ id: 'r' }] }],
        environments: [],
        warnings: [],
      });
    },
  });
  await renderWithMesa(
    <OpenSessionDraft value={open}>
      <SessionDraftPanel
        session="reef"
        project="harbor"
        checkout="/work/reef"
        revision={0}
        changes={[
          { path: 'api/openapi.yaml', index: ' ', workingTree: 'M' },
          { path: 'private.env', index: ' ', workingTree: 'M' },
          { path: 'swagger.json', index: 'D', workingTree: ' ' },
        ]}
      />
    </OpenSessionDraft>,
    bridge,
  );
  await attached();
  const button = document.querySelector<HTMLButtonElement>('button') ?? undefined;
  expect(button?.textContent).toContain('1 request');
  await click(button);
  await click(button);
  expect(open).toHaveBeenCalledWith(
    expect.objectContaining({
      session: 'reef',
      project: 'harbor',
      checkout: '/work/reef',
      file: 'api/openapi.yaml',
    }),
  );
  const [first, second] = open.mock.calls.map(([draft]) => draft.data.collections[0]);
  expect(first.id).not.toBe(second.id);
  expect(first.requests[0].id).not.toBe(second.requests[0].id);
  const reads = calls.filter((args) => args.includes('files'));
  expect(reads).toHaveLength(1);
  expect(reads[0]).toEqual(expect.arrayContaining(['/work/reef', 'api/openapi.yaml']));
  expect(calls.some((a) => a.includes('send') || a.includes('save'))).toBe(false);
});
