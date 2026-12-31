// @vitest-environment happy-dom
import type { ApiLibrary } from '@mesa/core/browser';
import { act } from 'react';
import { beforeEach, expect, test } from 'vitest';
import { useCommand } from '@/lib/calls/useCommand';
import {
  attached,
  button,
  click,
  envelope,
  failure,
  fakeBridge,
  fill,
  labelled,
  menuItems,
  renderWithMesa,
  tab,
} from '@/lib/testing';
import { ApiStudioScreen } from './ApiStudioScreen';
import { initialSettings } from './editor/settings';

// Where the last test left its workspace is kept.
beforeEach(() => localStorage.clear());

test('immediate GET drafts open from New and plus in a fresh workspace without saving or sending', async () => {
  const { bridge, calls } = fakeBridge({
    'api list': () => envelope({ revision: 0, workspaces: [] }),
  });
  await renderWithMesa(
    <ApiStudioScreen projects={[]} sessions={[]} onSession={() => {}} onFile={() => {}} />,
    bridge,
  );
  await attached();
  const url = () => labelled('Request URL') as HTMLInputElement;
  async function expectDraft(name: string) {
    await attached();
    expect(document.querySelector('[role="dialog"]')).toBeNull();
    expect(labelled('HTTP method')?.textContent).toBe('GET');
    expect(labelled('Request Params')).toBeDefined();
    expect(document.activeElement).toBe(url());
    expect(url().value).toBe('');
    expect((labelled('Request name') as HTMLInputElement).value).toBe(name);
    expect(labelled(`Close ${name}`)?.getAttribute('aria-description')).toBe('Unsaved changes');
  }
  await click(button('New'));
  await click(menuItems().find((item) => item.textContent === 'New request'));
  await expectDraft('Untitled request');
  await fill(url(), 'https://example.invalid/ships');
  await click(tab('Body'));
  await click(labelled('Add request'));
  await expectDraft('Untitled request 2');
  await fill(labelled('Request name') as HTMLInputElement, 'Second');
  await click(labelled('Close Second'));
  expect(button('Close tab')).toBeDefined();
  await click(button('Cancel'));
  await click(
    document.querySelector<HTMLElement>('button[title="Untitled request (unsaved changes)"]') ??
      undefined,
  );
  expect(url().value).toBe('https://example.invalid/ships');
  expect(labelled('Close Second')).toBeDefined();
  expect(calls.some((args) => args.includes('save') || args.includes('send'))).toBe(false);
});

test('the last HTTP result follows the request back to its folder without saving the response', async () => {
  const request = {
    id: 'a',
    name: 'List ships',
    folder: 'Fleet',
    method: 'GET',
    url: 'https://example.invalid/ships',
    description: '',
    body: '',
    headers: [],
    settings: {
      httpVersion: 'Auto',
      verifyTls: true,
      followRedirects: false,
      maxRedirects: 10,
      timeoutMs: 30000,
    },
  };
  const collection = {
    id: 'c',
    name: 'Harbor',
    requests: [request],
    variables: [],
    description: '',
  };
  const workspace = { id: 'w', name: 'Local', collections: [collection], environments: [] };
  let sent: unknown;
  const { bridge, calls } = fakeBridge({
    'api list': () => envelope({ revision: 1, workspaces: [workspace] }),
    'api send': (_, input) => {
      sent = JSON.parse(input ?? '{}');
      return envelope({ status: 422, elapsedMs: 32, bytes: 2, headers: [], body: '{}' });
    },
  });
  await renderWithMesa(
    <ApiStudioScreen projects={[]} sessions={[]} onSession={() => {}} onFile={() => {}} />,
    bridge,
  );
  await attached();
  expect(document.querySelector('[data-api-studio] h1 + [data-slot="badge"]')?.textContent).toBe(
    'Beta',
  );
  const row = () =>
    document.querySelector<HTMLElement>('[data-group="Fleet"] li button') ?? undefined;
  expect(row()?.textContent).toContain('/ships');
  const folder = () => document.querySelector<HTMLButtonElement>('[data-group="Fleet"] h3 button');
  const search = document.querySelector<HTMLInputElement>('[aria-label="Filter requests"]');
  await click(folder() ?? undefined);
  expect(row()).toBeUndefined();
  await fill(search, 'no matches');
  expect(folder()).toBeNull();
  await fill(search, 'ships');
  expect(row()?.textContent).toContain('/ships');
  await fill(search, '');
  expect(folder()?.getAttribute('aria-expanded')).toBe('false');
  await click(folder() ?? undefined);
  await click(row());
  const fields = document.querySelectorAll('input, textarea');
  expect(document.querySelector('[aria-label="Request URL"]')).toBeTruthy();
  for (const field of fields) {
    expect(field.getAttribute('autocapitalize')).toBe('off');
    expect(field.getAttribute('autocorrect')).toBe('off');
  }
  await click(document.querySelector<HTMLElement>('button[type="submit"]') ?? undefined);
  expect(sent).toEqual({ request, variables: [], attempt: expect.any(String), jar: 'w' });
  expect(document.querySelector('[aria-label="Response"]')?.textContent).toContain('422');
  await click(
    [...document.querySelectorAll('aside button')].find((b) => b.textContent === 'Harbor') as
      | HTMLButtonElement
      | undefined,
  );
  expect(row()?.textContent).toContain('422');
  expect(row()?.textContent).toContain('32 ms');
  await click(labelled('Add request to Fleet'));
  await attached();
  expect((labelled('Request folder') as HTMLInputElement).value).toBe('Fleet');
  expect(document.activeElement).toBe(labelled('Request URL'));
  expect(calls.filter((a) => a.includes('send'))).toHaveLength(1);
  expect(calls.some((a) => a.includes('save'))).toBe(false);
});

test('file selections belong to one send and cannot follow a changed form row', async () => {
  const part = { key: 'tag', value: 'sample.bin', enabled: true, description: '', file: true };
  const request = {
    id: 'r',
    name: 'Upload',
    auth: 'basic',
    method: 'POST',
    headers: [],
    body: '',
    folder: '',
    description: '',
    url: 'https://example.invalid/upload',
    bodyDraft: {
      mode: 'form-data',
      format: 'Text',
      multipart: [{ ...part, file: false, value: '{{label}}' }, part],
    },
    settings: {
      httpVersion: 'Auto',
      verifyTls: true,
      followRedirects: false,
      maxRedirects: 5,
      timeoutMs: 30000,
    },
  };
  const collection = {
    id: 'c',
    name: 'Harbor',
    requests: [request],
    variables: [],
    description: '',
  };
  const workspace = {
    id: 'w',
    name: 'Local',
    collections: [collection],
    environments: [],
    view: { current: 'r', tabs: ['r'] },
  };
  const attempts: string[] = [];
  let preview = '';
  let saved = '';
  const { bridge } = fakeBridge({
    'api list': () => envelope({ revision: 1, workspaces: [workspace] }),
    'api save': (_, input) => {
      saved = input ?? '';
      return envelope({ ...JSON.parse(saved), revision: 2 });
    },
    'api send': (_, input) => {
      attempts.push(input ?? '');
      return envelope({ status: 422, elapsedMs: 2, bytes: 2, headers: [], body: '{}' });
    },
    'api investigate': (_, input) => {
      preview = input ?? '';
      return envelope({
        attachments: [],
        finding: null,
        suggestion: 'Why?',
        revision: null,
        prompt: null,
      });
    },
  });
  await renderWithMesa(
    <ApiStudioScreen projects={[]} sessions={[]} onSession={() => {}} onFile={() => {}} />,
    bridge,
  );
  await attached();
  await click(tab('Body'));
  expect(button('Send')?.disabled).toBe(true);
  async function pick(label: string) {
    const input = labelled(label) as HTMLInputElement;
    const file = new File([new Uint8Array([0, 255, 1])], 'sample.bin');
    Object.defineProperty(input, 'files', { configurable: true, value: [file] });
    await act(async () => {
      input.dispatchEvent(new Event('change', { bubbles: true }));
      await new Promise((resolve) => setTimeout(resolve, 30));
    });
    expect(button('Send')?.disabled).toBe(false);
  }
  await pick('File 2');
  await fill(document.querySelector<HTMLInputElement>('[aria-label="Key 2"]'), 'other');
  expect(button('Send')?.disabled).toBe(true);
  await fill(document.querySelector<HTMLInputElement>('[aria-label="Key 2"]'), 'tag');
  expect(button('Send')?.disabled).toBe(true);
  await pick('File 2');
  await click(button('Save all'));
  expect(saved).toContain('sample.bin');
  expect(saved).not.toMatch(/AP8B|base64/);
  await click(button('Send'));
  expect(document.querySelector('[role=dialog]')?.textContent).toContain('sample.bin (3 bytes)');
  await fill('api-once-0', 'blue');
  await fill('credential-username', 'invented-user');
  await fill('credential-password', 'invented-password');
  await click(button('Send request'));
  expect(button('Send')?.disabled).toBe(true);
  await click(labelled('binary'));
  await pick('Binary body');
  await click(button('Send'));
  expect(button('Send request')?.disabled).toBe(true);
  await fill('credential-username', 'invented-user');
  await fill('credential-password', 'invented-password');
  await click(button('Send request'));
  expect(attempts).toHaveLength(2);
  const form = JSON.parse(attempts[0] ?? '');
  const binary = JSON.parse(attempts[1] ?? '');
  expect(form.files).toEqual([{ index: 1, key: 'tag', name: 'sample.bin', base64: 'AP8B' }]);
  expect(binary.files).toEqual([{ name: 'sample.bin', base64: 'AP8B' }]);
  expect(JSON.stringify([form.request, binary.request])).not.toContain('AP8B');
  expect(binary.connection.credentials.password).toBe('invented-password');
  await click(button('Investigate'));
  expect(JSON.parse(preview)).toMatchObject({ kind: 'investigate', response: { status: 422 } });
  expect(preview).not.toMatch(/AP8B|sample.bin|invented-|blue|base64|credentials/);
});

test('the library duplicates the chosen environment and the overview keeps chained paths and failures', async () => {
  const pair = { key: 'apiHost', value: 'http://127.0.0.1:9', enabled: true, description: '' };
  const request = {
    id: 'a',
    name: 'Start checkout',
    folder: 'Orders',
    method: 'GET',
    url: '{{apiHost}}{{api-path}}/checkout',
    headers: [],
    body: '',
    description: '',
    settings: initialSettings,
  };
  const collection = {
    id: 'c',
    name: 'Harbor',
    description: '',
    requests: [request],
    variables: [{ ...pair, key: 'api-path', value: '/v1' }],
  };
  const workspace = {
    id: 'w',
    name: 'Local',
    collections: [collection],
    environments: [
      { id: 'local', name: 'Local', variables: [pair] },
      { id: 'stage', name: 'Staging', variables: [{ ...pair, value: 'http://stage.invalid' }] },
    ],
    view: { current: 'a', tabs: ['a'], activeEnv: 'local' },
  };
  let current: ApiLibrary = { revision: 1, workspaces: [workspace] };
  let refresh!: () => Promise<void>;
  function Screen() {
    refresh = useCommand('api.list').refreshEverywhere;
    return <ApiStudioScreen projects={[]} sessions={[]} onSession={() => {}} onFile={() => {}} />;
  }
  let saved: ApiLibrary | undefined;
  const { bridge } = fakeBridge({
    'api list': () => envelope(current),
    'api send': () => failure('Could not connect.', 'internal'),
    'api save': (_, input) => {
      saved = JSON.parse(input ?? '');
      return envelope({ ...saved, revision: 2 });
    },
  });
  await renderWithMesa(<Screen />, bridge);
  await attached();
  await click(document.querySelector<HTMLElement>('button[type="submit"]') ?? undefined);
  await click(
    [...document.querySelectorAll<HTMLElement>('aside button')].find(
      (el) => el.textContent === 'Harbor',
    ),
  );
  const row = document.querySelector('[data-group="Orders"] li button')?.textContent;
  expect(row).toContain('{{api-path}}/checkout');
  expect(row).toContain('Failed');

  await click(labelled('Duplicate Staging'));
  current = {
    revision: 2,
    activeWorkspace: 'other',
    workspaces: [
      { ...workspace, archived: true },
      { id: 'other', name: 'Other', collections: [], environments: [] },
    ],
  };
  await act(async () => refresh());
  expect(document.body.innerHTML).not.toContain('stage.invalid');
  await click(button('Duplicate'));
  expect(document.body.textContent).toContain('The API library changed elsewhere');
  await click(button('Save all'));
  expect(saved?.revision).toBe(1);
  expect(saved?.activeWorkspace).toBe('w');
  const environments = saved?.workspaces[0]?.environments ?? [];
  expect(environments.map((e) => e.name)).toEqual(['Local', 'Staging', 'Staging copy']);
  expect(environments[2]?.variables).toEqual(environments[1]?.variables);
  expect(environments[2]?.id).not.toBe('stage');
  expect(saved?.workspaces[0]?.view?.activeEnv).toBe('local');
  await click(button('API specs'));
  expect(document.querySelector('[data-testid="api-contract"]')).not.toBeNull();
});
