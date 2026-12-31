// @vitest-environment happy-dom
import { expect, test, vi } from 'vitest';
import {
  attached,
  button,
  chooseAuth,
  click,
  envelope,
  failure,
  fakeBridge,
  fakePlatform,
  fill,
  labelled,
  radio,
  renderWithMesa,
  tab,
} from '@/lib/testing';
import { ApiStudioScreen } from '../ApiStudioScreen';
import { SessionDraftPanel } from '../SessionDraftPanel';
import { OpenSessionDraft, type SessionDraft } from '../sessionDraft';

test('workspace sharing reviews a stale export, copies only the handoff and restores a conflict as a draft', async () => {
  const secret = 'fixture-only-value';
  const header = { key: 'X-Region', value: '{{region}}', enabled: true, description: '' };
  const region = { name: 'Region', method: 'GET', url: '{{host}}/region', body: '', folder: '' };
  const local = {
    id: 'fleet',
    name: 'Fleet',
    description: secret,
    variables: [],
    requests: [
      {
        id: 'one',
        name: 'Local ships',
        method: 'GET',
        url: '{{host}}/ships',
        folder: '',
        headers: [],
        body: secret,
      },
      {
        id: 'changed',
        name: 'GET {{baseUrl}}/{{path1}}',
        method: 'POST',
        url: '{{host}}/ships',
        folder: 'Local',
        headers: [],
        body: secret,
      },
      { ...region, id: 'region', headers: [header] },
    ],
  };
  const output = { source: 'data.id', name: 'shipId' };
  const mixed = {
    ...local,
    id: 'mixed',
    name: 'Mixed',
    requests: [
      { ...local.requests[0], id: 'mixed-http' },
      {
        ...local.requests[0],
        id: 'events',
        name: 'Updates',
        client: { kind: 'SSE', lastEventId: '', eventName: '' },
      },
    ],
  };
  const origin = { workspace: 'Harbor', revision: 5, author: 'Bea' };
  const request = {
    name: 'GET {{baseUrl}}/{{path1}}',
    method: 'GET',
    url: '{{baseUrl}}/{{path1}}?{{queryName1}}={{queryValue1}}&{{queryName2}}={{queryValue2}}',
    headers: [],
    body: '',
  };
  const file = {
    mesaWorkspace: 1,
    origin,
    collections: [{ name: 'Fleet', requests: [{ ...request, needs_auth: true }], variables: [] }],
  };
  const draft = {
    handoff: origin,
    collections: [
      {
        ...file.collections[0],
        id: 'new',
        description: '',
        requests: [
          {
            ...request,
            id: 'new-request',
            auth: 'blocked',
            folder: '',
            description: '',
            settings: {
              httpVersion: 'Auto',
              verifyTls: true,
              followRedirects: false,
              maxRedirects: 10,
              timeoutMs: 30000,
            },
          },
        ],
      },
    ],
    environments: [],
    warnings: [],
  };
  const gitDraft = {
    ...draft,
    collections: draft.collections.map((c) => ({
      ...c,
      requests: [
        ...c.requests.map((r) => ({ ...r, runnerHooks: { output } })),
        { ...region, id: 'incoming-region', headers: [{ ...header, enabled: false }] },
      ],
    })),
  };
  const actions: unknown[] = [];
  const platform = fakePlatform();
  const { bridge, calls } = fakeBridge({
    'api list': () =>
      envelope({
        revision: actions.length ? 5 : 4,
        workspaces: [
          {
            id: 'west',
            name: 'Harbor',
            collections: [
              local,
              mixed,
              {
                ...local,
                id: 'capture',
                name: 'Capture',
                requests: [{ ...local.requests[0], id: 'capture-one', runnerHooks: { output } }],
              },
              {
                ...local,
                id: 'gated',
                name: 'Checked capture',
                requests: [
                  {
                    ...local.requests[0],
                    id: 'gated-one',
                    runnerHooks: { output },
                    checks: [{ kind: 'status', value: 200 }],
                  },
                ],
              },
              {
                ...local,
                id: 'hooks',
                name: 'With hooks',
                requests: [{ ...local.requests[0], id: 'with-hooks', runnerHooks: { waitMs: 20 } }],
              },
            ],
            environments: [],
          },
        ],
      }),
    'api share': (_, input) => {
      const action = JSON.parse(input ?? '');
      actions.push(action);
      return action.revision === 4
        ? failure('Library changed from v4 to v5.', 'conflict')
        : envelope(file);
    },
    'api draft': () => envelope({ sources: [] }),
    'api plan': (_, input) => {
      expect(input).not.toContain(secret);
      const { choices } = JSON.parse(input ?? '{}');
      const action = choices?.new ?? 'copy';
      return envelope([
        {
          id: 'new',
          action,
          targetId: local.id,
          requestIds: {},
          matchKind: 'name',
          name: action === 'copy' ? 'Fleet (2)' : 'Fleet',
        },
      ]);
    },
    'files read': () => envelope({ text: platform.pasteboard[0], revision: 'r1' }),
    'api handoff': (_, input) => {
      const source = JSON.parse(input ?? '');
      return source.snapshot === 'prior'
        ? failure('The handoff changed. Review the file again.', 'conflict')
        : envelope({ draft: gitDraft, target: 'abc123', snapshot: 'prior' });
    },
    'api import': (_, input) =>
      input === platform.pasteboard[0] ? envelope(draft) : failure('Wrong handoff'),
  });
  const byId = await renderWithMesa(
    <ApiStudioScreen projects={[]} sessions={[]} onFile={() => {}} onSession={() => {}} />,
    bridge,
    platform,
  );
  await attached();
  await click(button('Handoff'));
  expect(byId('api-sharing')[0]?.textContent).toContain(
    'Only HTTP templates and built-in lodash.get captures without response checks can be shared.',
  );
  expect(byId('api-sharing')[0]?.textContent).toContain('Includes lodash.get response paths');
  const gated = Array.from(document.querySelectorAll('label')).find((l) =>
    l.textContent?.includes('Checked capture'),
  );
  expect.soft(gated?.querySelector<HTMLButtonElement>('[role="checkbox"]')?.disabled).toBe(true);
  await fill(document.querySelector<HTMLInputElement>('[aria-label="Author label"]'), 'Bea');
  await click(button('Preview handoff'));
  expect(byId('api-sharing')[0]?.textContent).toContain('Library changed from v4 to v5');
  expect(button('Copy JSON')).toBeUndefined();
  await click(button('Close'));
  await click(button('Discard'));
  await click(labelled('Reload library'));
  await click(button('Handoff'));
  await fill(document.querySelector<HTMLInputElement>('[aria-label="Author label"]'), 'Bea');
  await click(button('Preview handoff'));
  expect(actions[1]).toEqual({
    workspace: 'west',
    revision: 5,
    author: 'Bea',
    includePaths: false,
    collections: ['fleet'],
  });
  await click(button('Copy JSON'));
  expect(JSON.parse(platform.pasteboard[0] ?? '')).toEqual(file);
  await click(button('Back'));
  await click(button('Restore from file'));
  await click(button('From Git revision'));
  await fill(
    document.querySelector<HTMLInputElement>('[placeholder="/Users/me/Projects/fleet"]'),
    '/repo',
  );
  await fill(document.querySelector<HTMLInputElement>('[placeholder="Working tree"]'), 'main');
  await click(button('Preview import'));
  await attached();
  expect(byId('api-import')[0]?.textContent).toContain('abc123');
  expect(byId('api-import')[0]?.textContent).toContain('Body or headers differ or are masked');
  expect(byId('api-import')[0]?.textContent).toContain('X-Region {{region}} (disabled)');
  expect(byId('api-import')[0]?.textContent).toContain('lodash.get captures data.id as shipId');
  await click(button('Add to workspace'));
  expect(byId('api-import')[0]?.textContent).toContain('The handoff changed');
  expect(labelled('Workspace')?.textContent).not.toContain('Unsaved');
  await click(button('Cancel'));
  expect(button('Fleet (2)')).toBeUndefined();
  await click(button('Import'));
  await click(tab('Paste text'));
  await fill(
    document.querySelector<HTMLTextAreaElement>('[aria-label="API definition"]'),
    platform.pasteboard[0] ?? '',
  );
  await click(button('Preview import'));
  await attached();
  const panel = byId('api-import')[0];
  expect(panel?.textContent).toContain('Harbor from Bea, revision 5');
  expect(panel?.textContent).toContain(
    'Absent from this handoff, kept in Harbor: Mixed, Capture, Checked capture, With hooks',
  );
  expect(panel?.textContent).toContain('Local ships');
  expect(panel?.textContent).toContain(request.name);
  expect(panel?.textContent).toContain(request.url);
  expect(panel?.textContent).toContain('Choose authorization before sending.');
  expect(panel?.textContent).toContain('Method changed');
  expect(panel?.textContent).toContain('Local only, kept');
  expect(panel?.textContent).not.toContain(secret);
  expect(panel?.textContent).toContain('Copy as Fleet (2)');
  expect(radio('Replace')).toBeUndefined();
  expect(radio('Merge')).toBeTruthy();
  await click(radio('Skip'));
  expect(button('Add to workspace')?.disabled).toBe(true);
  await click(radio('Copy'));
  const revisions = () =>
    calls.filter((args) => args.includes('api') && args.includes('list')).length;
  const before = revisions();
  await click(button('Add to workspace'));
  expect(revisions()).toBe(before + 1);
  expect(button('Fleet (2)')).toBeTruthy();
  expect(button('Fleet')).toBeTruthy();
  expect(labelled('Workspace')?.textContent).toContain('Unsaved');
  await click(
    document.querySelector<HTMLButtonElement>(`aside button[title="${request.name}"]`) ?? undefined,
  );
  expect(button('Send')?.disabled).toBe(true);
  await chooseAuth('bearer');
  expect(button('Send')?.disabled).toBe(false);
  const open = vi.fn<(draft: SessionDraft) => void>();
  await renderWithMesa(
    <OpenSessionDraft value={open}>
      <SessionDraftPanel
        session="reef"
        project="harbor"
        draftOwners={{ current: new Map() }}
        changes={[
          { path: 'review.mesa-api.json', index: ' ', workingTree: 'M' },
          { path: 'conflict.mesa-api.json', index: 'U', workingTree: 'U', conflicted: true },
          { path: 'deleted.mesa-api.json', index: 'D', workingTree: ' ' },
        ]}
      />
    </OpenSessionDraft>,
    bridge,
  );
  await attached();
  const reopen = button('Open in API Studio 1 request');
  await click(reopen);
  await click(reopen);
  const ids = open.mock.calls.map(([draft]) => draft.data.collections[0]?.id);
  expect(new Set(ids).size).toBe(2);
  expect(open).toHaveBeenCalledWith(
    expect.objectContaining({ file: 'review.mesa-api.json', fileRevision: 'r1' }),
  );
  expect(calls.filter((args) => args.includes('files'))).toHaveLength(1);
  expect(calls.some((args) => args.includes('save') || args.includes('send'))).toBe(false);
});
