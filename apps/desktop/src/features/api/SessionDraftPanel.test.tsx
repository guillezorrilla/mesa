// @vitest-environment happy-dom
import { useState } from 'react';
import { expect, test } from 'vitest';
import { KeptScreen } from '@/components/layout/KeptScreen';
import { FileTabsRoot } from '@/features/files/tabs/useFileTabs';
import { SessionsScreen } from '@/features/sessions/SessionsScreen';
import {
  attached,
  button,
  click,
  envelope,
  fakeBridge,
  fill,
  labelled,
  managedRow,
  renderWithMesa,
  tab,
} from '@/lib/testing';
import { ApiStudioScreen } from './ApiStudioScreen';
import { SessionDraftPanel } from './SessionDraftPanel';
import { OpenSessionDraft, type SessionDraft } from './sessionDraft';

const session = 'aaaaaaaa';
const checkout = '/work/reef';
function Workspace() {
  const [draft, setDraft] = useState<SessionDraft>();
  const [studio, show] = useState(false);
  return (
    <FileTabsRoot>
      <OpenSessionDraft
        value={(source) => {
          setDraft(source);
          show(true);
        }}
      >
        <div hidden={studio}>
          <SessionsScreen selectedSession={studio ? undefined : session} />
        </div>
      </OpenSessionDraft>
      {studio && (
        <button type="button" onClick={() => show(false)}>
          Back to session
        </button>
      )}
      <KeptScreen shown={studio}>
        <ApiStudioScreen
          draft={draft}
          clearDraft={() => setDraft(undefined)}
          projects={[]}
          sessions={[]}
          onFile={() => {}}
          onSession={(id) => {
            expect(id).toBe(session);
            show(false);
          }}
        />
      </KeptScreen>
    </FileTabsRoot>
  );
}

test('backend sync opens one unsent checkout draft with Git closed and preserves edits on refresh', async () => {
  const path = 'src/routes.ts';
  let changes = [{ path, index: ' ', workingTree: 'M' }];
  let branch = 'reef';
  let name = 'List ships';
  const request = {
    id: 'r',
    method: 'PATCH',
    url: 'http://localhost:4242/ships',
    folder: '',
    headers: [],
    description: '',
    body: '{}',
    checks: [{ kind: 'status', value: 200 }],
    settings: {
      timeoutMs: 30000,
      verifyTls: true,
      followRedirects: false,
      maxRedirects: 10,
      httpVersion: 'Auto',
    },
  };
  const { bridge, calls } = fakeBridge({
    sessions: () =>
      envelope([managedRow(session, { agent: 'codex', worktree: { path: checkout, branch } })]),
    'git status': () => envelope({ branch, changes }),
    'api list': () => envelope({ revision: 0, workspaces: [] }),
    'api draft': (_, input) => {
      const status = JSON.parse(input ?? '{}');
      if (status.resolve) {
        const { mine, incoming, accepted, baseline } = status.resolve;
        expect(accepted).toBe('Read ships');
        expect(baseline.name).toBe(accepted);
        return envelope({ ...mine, name: incoming.name });
      }
      expect(status).toMatchObject({ branch, changes });
      if (!changes.length) expect(status.owners).toEqual({ r: path });
      return envelope({
        collection: {
          id: 'c',
          name: 'Harbor',
          requests: name ? [{ ...request, name }] : [],
          description: '',
          variables: [],
        },
        versions: name ? { r: name } : {},
        baselines: name ? { r: { name } } : {},
        owners: name ? { r: path } : {},
        compared: [path],
        head: null,
        revision: name,
        sources: [{ path, revision: '12345678' }],
        created: name ? 1 : 0,
        changed: 0,
        retired: name ? [] : ['r'],
        server: { url: 'http://localhost:4242', running: true },
        warnings: ['Review inferred examples.'],
      });
    },
  });
  await renderWithMesa(<Workspace />, bridge);
  await attached();
  expect(document.querySelector('[aria-label="Session Git"]')).toBeNull();
  expect(document.body.textContent).toContain('1 unsent, 1 created');
  expect(document.body.textContent).toContain(checkout);
  expect(document.body.textContent).toContain('http://localhost:4242 (running)');
  await click(button('Pause refresh'));
  await click(button('Resume refresh'));
  await attached();
  expect(document.body.textContent).toContain('Review inferred examples.');
  expect(calls.find((args) => args.includes('draft'))).toEqual([
    '--json',
    'api',
    'draft',
    'lantern-cove',
    '--checkout',
    checkout,
  ]);
  const open = async () => {
    expect(button('Open in API Studio')).toBeDefined();
    await click(button('Open in API Studio'));
    await attached();
    expect(document.querySelector('[role="dialog"]')).toBeNull();
    expect(document.querySelectorAll('aside li')).toHaveLength(1);
    expect(document.body.textContent).toContain(path);
  };
  await open();
  expect(button('HarborMesa')).toBeDefined();
  name = 'Read ships';
  await click(button('Source session'));
  await open();
  const row = () => document.querySelector<HTMLButtonElement>('aside li button') ?? undefined;
  expect(row()?.textContent).toContain('Read ships');
  await click(row());
  const folder = document.querySelector<HTMLInputElement>('[aria-label="Request folder"]');
  await fill(folder, 'orders/shipments');
  expect(folder?.title).toBe('orders/shipments');
  await fill(folder, '');
  expect(folder?.title).toBe('Folder');
  await fill(document.querySelector<HTMLInputElement>('[aria-label="Request name"]'), 'My ships');
  await click(tab('Body'));
  const body = () => document.querySelector<HTMLTextAreaElement>('[aria-label="JSON body"]');
  await fill(body(), '{"size":42}');
  await click(tab('Tests'));
  const check = () => document.querySelector<HTMLInputElement>('[aria-label="Expected value 1"]');
  await click(labelled('Edit check 1'));
  await fill(check(), '204');
  name = 'All ships';
  await click(button('Source session'));
  await open();
  expect(row()?.textContent).toContain('My ships');
  expect(button('Keep mine')).toBeDefined();
  await click(button('Accept update'));
  expect(row()?.textContent).toContain('All ships');
  await click(row());
  await click(tab('Tests'));
  await click(labelled('Edit check 1'));
  expect(check()?.value).toBe('204');
  await click(tab('Body'));
  expect(body()?.value).toBe('{"size":42}');
  await click(button('Undo update'));
  expect(row()?.textContent).toContain('My ships');
  await click(button('Keep mine'));
  await click(button('Source session'));
  await open();
  expect(button('Keep mine')).toBeUndefined();
  expect(row()?.textContent).toContain('My ships');
  await click(button('Detach'));
  expect(button('HarborMesa')).toBeUndefined();
  expect(button('Source session')).toBeUndefined();
  name = '';
  branch = 'empty';
  changes = [];
  // Return using the ordinary session navigation, even after detaching its source link.
  await click(button('Back to session'));
  await open();
  expect(button('Remove retired request')).toBeUndefined();
  await click(button('Reconnect draft'));
  await click(button('Remove retired request'));
  expect(row()).toBeUndefined();
  await click(button('Undo update'));
  expect(row()?.textContent).toContain('My ships');
  name = 'Fork ships';
  changes = [{ path, index: '?', workingTree: '?' }];
  await click(button('Source session'));
  await open();
  await click(button('Fork draft'));
  expect(row()?.textContent).toContain('Fork ships');
  expect(button('Detach')).toBeUndefined();
  expect(
    calls.some((args) => args.includes('send') || args.includes('save') || args.includes('import')),
  ).toBe(false);
});

test('backend sync stays paused after leaving the session and can resume', async () => {
  const path = 'openapi.json';
  const { bridge, calls } = fakeBridge({
    'api draft': () =>
      envelope({
        collection: { id: 'c', name: 'Harbor', requests: [], description: '', variables: [] },
        versions: {},
        baselines: {},
        owners: {},
        compared: [path],
        head: null,
        revision: '1',
        sources: [{ path, deleted: false }],
        created: 0,
        changed: 0,
        retired: ['r'],
        warnings: [],
      }),
  });
  const panel = (id = session) => (
    <OpenSessionDraft value={() => {}}>
      <SessionDraftPanel
        draftOwners={{ current: new Map() }}
        project="harbor"
        session={id}
        checkout={checkout}
        changes={[]}
      />
    </OpenSessionDraft>
  );
  await renderWithMesa(panel(), bridge);
  await attached();
  await click(button('Pause refresh'));
  const reads = () => calls.filter((args) => args.includes('draft')).length;
  await renderWithMesa(panel(), bridge);
  await attached();
  expect(document.body.textContent).toContain('refresh is paused');
  await renderWithMesa(panel('bbbbbbbb'), bridge);
  await attached();
  expect(document.body.textContent).toContain('1 retired');
  await renderWithMesa(panel(), bridge);
  await attached();
  const before = reads();
  await click(button('Resume refresh'));
  await attached();
  expect(reads()).toBeGreaterThan(before);
  expect(document.body.textContent).toContain('1 retired');
});
