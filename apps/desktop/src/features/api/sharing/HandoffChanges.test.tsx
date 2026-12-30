// @vitest-environment happy-dom
import type { ApiHandoffChange } from '@mesa/core/browser';
import { beforeEach, expect, test, vi } from 'vitest';
import {
  attached,
  button,
  click,
  envelope,
  failure,
  fakeBridge,
  fill,
  radio,
  renderWithMesa,
  tab,
} from '@/lib/testing';
import { ApiStudioScreen } from '../ApiStudioScreen';
import { HandoffChanges } from './HandoffChanges';

// Where the last test left its workspace is kept.
beforeEach(() => localStorage.clear());

test('workspace sharing merges only accepted changes and undo restores the saved collection', async () => {
  const secret = 'fixture-only-value';
  const settings = {
    httpVersion: 'Auto',
    verifyTls: true,
    followRedirects: false,
    maxRedirects: 10,
    timeoutMs: 30000,
  };
  const row = (id: string, name: string, method: string) => ({
    id,
    name,
    method,
    url: '{{baseUrl}}/ships',
    folder: '',
    description: '',
    headers: [],
    body: '',
    settings,
  });
  const collection = { id: 'fleet', name: 'Fleet', description: '', variables: [] };
  const local = {
    ...collection,
    requests: [
      { ...row('one', 'List', 'GET'), body: secret },
      row('two', 'Find', 'PATCH'),
      row('own', 'Dock', 'GET'),
    ],
  };
  const runnerHooks = { output: { source: 'data.id', name: 'shipId' } };
  const incoming = {
    ...collection,
    id: 'incoming',
    requests: [{ ...row('new-one', 'List', 'POST'), runnerHooks }, row('new-two', 'Find', 'PUT')],
  };
  const merged = {
    ...local,
    requests: local.requests.map((r, i) => (i ? r : { ...r, method: 'POST', runnerHooks })),
  };
  const shown = {
    subject: 'request',
    kind: 'edited',
    fields: ['method'],
    acceptable: true,
    accepted: false,
  };
  const reviewed: { accept: string[]; base?: unknown }[] = [];
  const saved: { revision: number; workspaces: { collections: unknown[] }[] }[] = [];
  const { bridge } = fakeBridge({
    'api list': () =>
      envelope({
        revision: 4 + saved.length,
        workspaces: [{ id: 'west', name: 'Harbor', collections: [local], environments: [] }],
      }),
    'api draft': () => envelope({ sources: [] }),
    'api plan': (_, input) => {
      const action = JSON.parse(input ?? '{}').choices?.incoming ?? 'copy';
      const name = action === 'copy' ? 'Fleet (2)' : 'Fleet';
      return envelope([
        { id: 'incoming', action, targetId: 'fleet', requestIds: {}, matchKind: 'name', name },
      ]);
    },
    'api handoff': (_, input) => {
      const { reconcile, ...source } = JSON.parse(input ?? '{}');
      if (!reconcile) {
        expect(source.base).toBe('v1');
        return envelope({
          draft: {
            handoff: { workspace: 'Harbor', revision: 5, author: 'Bea' },
            collections: [incoming],
            environments: [],
            warnings: [],
          },
          target: null,
          base: { target: 'abc123', collections: [incoming] },
          snapshot: 'seen',
        });
      }
      reviewed.push(reconcile);
      expect(reconcile.local).toEqual(local);
      const accepted = reconcile.accept.includes('incoming:new-one');
      return envelope({
        changes: [
          {
            ...shown,
            id: 'incoming:new-one',
            name: 'List',
            fields: ['method', 'capture'],
            side: 'incoming',
            accepted,
          },
          { ...shown, id: 'new-two', name: 'Find', side: 'both' },
          { ...shown, id: 'own', name: 'Dock', kind: 'removed', side: 'local', acceptable: false },
        ],
        collection: accepted ? merged : local,
      });
    },
    'api save': (_, input) => {
      if (!input) return failure('Nothing to save');
      saved.push(JSON.parse(input));
      return envelope({ revision: 4 + saved.length });
    },
  });
  const byId = await renderWithMesa(
    <ApiStudioScreen projects={[]} sessions={[]} onFile={() => {}} onSession={() => {}} />,
    bridge,
  );
  const type = (placeholder: string, text: string) =>
    fill(document.querySelector<HTMLInputElement>(`[placeholder="${placeholder}"]`), text);
  await attached();
  await click(button('Import'));
  await click(tab('Files'));
  await click(button('From Git revision'));
  await type('/Users/me/Projects/fleet', '/repo');
  await type('Commit both copies started from', 'v1');
  await click(button('Preview import'));
  await attached();
  await click(radio('Merge'));
  await attached();
  const panel = byId('api-import')[0];
  expect(panel?.textContent).toContain('0 of 2 accepted');
  expect(panel?.textContent).toContain('Conflict');
  expect(panel?.textContent).toContain('captures data.id as shipId');
  expect(panel?.textContent).toContain('{{baseUrl}}/ships');
  expect(panel?.textContent).toContain('Added here, kept');
  expect(panel?.textContent).not.toContain(secret);
  expect(button('Apply accepted changes')?.disabled).toBe(true);

  const boxes = panel?.querySelectorAll<HTMLButtonElement>('fieldset [role="checkbox"]');
  expect(boxes).toHaveLength(2);
  await click(button('Accept clear changes'));
  await attached();
  expect(reviewed.at(-1)).toMatchObject({ accept: ['incoming:new-one'] });
  await click(button('Clear all'));
  await attached();
  expect(panel?.textContent).toContain('0 of 2 accepted');
  await click(boxes?.[0]);
  await attached();
  expect(panel?.textContent).toContain('1 of 2 accepted');
  expect(reviewed.at(-1)).toMatchObject({ accept: ['incoming:new-one'], base: [incoming] });
  await click(button('Apply accepted changes'));
  await attached();
  await click(button('Save all'));
  await attached();
  expect(saved.at(-1)?.workspaces[0]?.collections).toEqual([merged]);
  await click(button('Undo import'));
  await click(button('Save all'));
  await attached();
  expect(saved.at(-1)?.workspaces[0]?.collections).toEqual([local]);
});

test('workspace sharing leaves conflicts, repeats, header and unknown removals out of the bulk action', async () => {
  const change = (
    id: string,
    kind: ApiHandoffChange['kind'],
    more?: Partial<ApiHandoffChange>,
  ): ApiHandoffChange => ({
    id,
    kind,
    name: id,
    subject: 'request',
    acceptable: true,
    accepted: false,
    ...more,
  });
  const accept = vi.fn<(ids: string[]) => void>();
  await renderWithMesa(
    <HandoffChanges
      name="Fleet"
      accepted={['conflict']}
      accept={accept}
      changes={[
        change('added', 'added'),
        change('conflict', 'edited', {
          side: 'both',
          fields: ['headers'],
          local: 'GET {{baseUrl}}/ships\nX-Region: {{west}}',
          incoming: 'GET {{baseUrl}}/ships\nX-Region: {{east}}',
        }),
        change('repeat', 'ambiguous'),
        change('unknown', 'removed'),
        change('dropped', 'removed', { side: 'incoming' }),
        change('off', 'removed', {
          subject: 'headers',
          side: 'incoming',
          fields: ['removedHeaders'],
          local: 'GET {{baseUrl}}/ships\nX-Shop (value not shown)',
        }),
      ]}
    />,
    fakeBridge({}).bridge,
  );
  expect(document.body.textContent).toContain('X-Region: {{west}}');
  expect(document.body.textContent).toContain('X-Region: {{east}}');
  expect(document.body.textContent).toContain('X-Shop (value not shown)');
  expect(document.body.textContent).toContain('They may only be turned off there');
  expect(button('Accept all')).toBeUndefined();
  await click(button('Accept clear changes'));
  expect(accept).toHaveBeenCalledWith(['conflict', 'added', 'dropped']);
  await click(document.querySelectorAll<HTMLElement>('[role="checkbox"]')[5]);
  expect(accept).toHaveBeenLastCalledWith(['conflict', 'off']);
});
