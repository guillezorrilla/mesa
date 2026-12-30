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
  managedRow,
  renderWithMesa,
} from '@/lib/testing';
import { ApiStudioScreen } from './ApiStudioScreen';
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
        {!studio && <SessionsScreen selectedSession={session} />}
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
  const path = 'api/openapi.yaml';
  const changes = [{ path, index: ' ', workingTree: 'M' }];
  let name = 'List ships';
  const request = {
    id: 'r',
    method: 'GET',
    url: 'http://localhost:4242/ships',
    folder: '',
    headers: [],
    description: '',
    body: '',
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
      envelope([managedRow(session, { worktree: { path: checkout, branch: 'reef' } })]),
    'git status': () => envelope({ branch: 'reef', changes }),
    'api list': () => envelope({ revision: 0, workspaces: [] }),
    'api draft': (_, input) => {
      expect(JSON.parse(input ?? '{}')).toMatchObject({ branch: 'reef', changes });
      return envelope({
        collection: {
          id: 'c',
          name: 'Harbor',
          requests: name ? [{ ...request, name }] : [],
          description: '',
          variables: [],
        },
        owners: name ? { r: path } : {},
        compared: [path],
        head: null,
        revision: name,
        sources: [{ path, revision: '12345678' }],
        created: name ? 1 : 0,
        changed: 0,
        retired: name ? [] : ['r'],
        warnings: ['Review inferred examples.'],
      });
    },
  });
  await renderWithMesa(<Workspace />, bridge);
  await attached();
  expect(document.querySelector('[aria-label="Session Git"]')).toBeNull();
  expect(document.body.textContent).toContain('1 unsent, 1 created');
  expect(document.body.textContent).toContain('Review inferred examples.');
  expect(calls.find((args) => args.includes('draft'))).toContain(checkout);
  const open = async () => {
    expect(button('Open in API Studio')).toBeDefined();
    await click(button('Open in API Studio'));
    await attached();
    expect(document.querySelector('[role="dialog"]')).toBeNull();
    expect(document.querySelectorAll('aside li')).toHaveLength(1);
    expect(document.body.textContent).toContain(path);
  };
  await open();
  name = 'Read ships';
  await click(button('Source session'));
  await open();
  const row = () => document.querySelector<HTMLButtonElement>('aside li button') ?? undefined;
  expect(row()?.textContent).toContain('Read ships');
  await click(row());
  await fill(document.querySelector<HTMLInputElement>('[aria-label="Request name"]'), 'My ships');
  name = 'All ships';
  await click(button('Source session'));
  await open();
  expect(row()?.textContent).toContain('My ships');
  expect(button('Keep mine')).toBeDefined();
  await click(button('Accept update'));
  expect(row()?.textContent).toContain('All ships');
  await click(button('Undo update'));
  expect(row()?.textContent).toContain('My ships');
  await click(button('Keep mine'));
  await click(button('Detach'));
  expect(button('Source session')).toBeUndefined();
  name = '';
  // Return using the ordinary session navigation, even after detaching its source link.
  await click(button('Back to session'));
  await open();
  expect(button('Remove retired request')).toBeUndefined();
  await click(button('Reconnect draft'));
  await click(button('Remove retired request'));
  expect(row()).toBeUndefined();
  await click(button('Undo update'));
  expect(row()?.textContent).toContain('My ships');
  expect(
    calls.some((args) => args.includes('send') || args.includes('save') || args.includes('import')),
  ).toBe(false);
});
