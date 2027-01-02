// @vitest-environment happy-dom
import type { ApiLibrary, ApiPlanInput } from '@mesa/core/browser';
import { act } from 'react';
import { beforeEach, expect, test } from 'vitest';
import {
  attached,
  button,
  choose,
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
import { initialSettings } from '../editor/settings';

// Where the last test left its workspace is kept.
beforeEach(() => localStorage.clear());

async function previewFiles(files: File[]) {
  await click(button('Import'));
  const picker = labelled('Definition file');
  Object.defineProperty(picker, 'files', { value: files });
  await act(async () => {
    picker?.dispatchEvent(new Event('change', { bubbles: true }));
  });
  expect(button('Choose files')).toBeUndefined();
  expect(button('Add files')).toBeDefined();
  expect(document.querySelectorAll('[aria-label="Selected files"] li')).toHaveLength(files.length);
  await click(button('Preview import'));
  await attached();
}

test('migration roundtrip previews, cancels, replaces and restores the prior draft', async () => {
  const requests = ['capture', 'consume'].map((id) => ({
    id,
    name: id,
    method: 'GET',
    folder: '',
    postmanId: id,
    url: 'https://example.invalid',
    body: '',
    headers: [],
    description: '',
    settings: initialSettings,
  }));
  const collection = { id: 'c', name: 'Fleet', description: 'Saved', requests, variables: [] };
  const environment = {
    id: 'e',
    name: 'Bay',
    variables: [{ key: 'host', value: 'local-canary', enabled: true, description: '' }],
  };
  const workspace = {
    id: 'w',
    name: 'West',
    collections: [collection],
    environments: [environment],
  };
  const other = { id: 'east', name: 'East', collections: [], environments: [] };
  const writes: ApiLibrary[] = [];
  const plans: string[] = [];
  const command = "curl -XGET 'https://example.invalid/ships'";
  const inputs: (string | undefined)[] = [];
  const definition = (text?: string) =>
    text === 'fleet'
      ? {
          collections: [
            {
              ...collection,
              id: 'new-c',
              requests: [...requests].reverse().map((r) => ({ ...r, id: `new-${r.id}` })),
              name: 'Ships',
              description: 'Incoming',
              variables: [{ key: 'port', value: '8080', enabled: true, description: '' }],
            },
          ],
          environments: [],
          warnings: ['Skipped scripts.'],
          unsupported: { 'Saved examples': 1 },
          resources: [
            {
              kind: 'Disabled script marker',
              scope: 'collection',
              status: 'Preserved inertly',
            },
            {
              kind: 'Disabled script marker',
              scope: 'collection',
              status: 'Preserved inertly',
            },
            { kind: 'Authorization', scope: 'collection', status: 'Requires access' },
            { kind: 'Saved example', scope: 'request', status: 'Unsupported' },
          ],
        }
      : {
          collections: [],
          environments: [{ id: 'new-e', name: 'Bay', variables: [] }],
          warnings: [],
        };
  const { bridge, calls } = fakeBridge({
    'api list': () => envelope({ revision: 3, workspaces: [workspace, other] }),
    'api import': (_, input) => {
      inputs.push(input);
      return envelope(definition(input));
    },
    'api archive': (_, input) =>
      envelope(
        JSON.parse(input ?? '').files.map(({ file, text }: { file: string; text: string }) =>
          text === 'bad'
            ? { file, error: 'Expected a JSON file.' }
            : { file, data: definition(text) },
        ),
      ),
    'api plan': (_, input) => {
      plans.push(input ?? '');
      const { all = 'copy', choices } = JSON.parse(input ?? '{}') as ApiPlanInput;
      const env = choices?.['new-e'] ?? all;
      return envelope([
        {
          id: 'new-c',
          action: all,
          additions: all === 'merge' ? { requests: [], variables: [0] } : undefined,
          targetId: 'c',
          name: 'Ships',
          matchKind: 'postmanId',
          requestIds: { 'new-capture': 'capture', 'new-consume': 'consume' },
        },
        {
          id: 'new-e',
          action: env,
          additions: env === 'merge' ? { requests: [], variables: [] } : undefined,
          targetId: 'e',
          name: env === 'copy' ? 'Bay (2)' : 'Bay',
          matchKind: 'name',
          requestIds: {},
        },
      ]);
    },
    'api export': () => envelope({ info: { name: 'API templates' }, item: [] }),
    'api save': (_, input) => {
      const library = JSON.parse(input ?? '{}') as ApiLibrary;
      if (library.importUndo && writes.length === 2)
        return failure('Give each API item a name.', 'usage', { reason: 'invalid_import_undo' });
      writes.push(library);
      return envelope({ ...library, revision: library.revision + 1 });
    },
  });
  const platform = fakePlatform();
  const find = await renderWithMesa(
    <ApiStudioScreen projects={[]} sessions={[]} onFile={() => {}} onSession={() => {}} />,
    bridge,
    platform,
  );
  await attached();
  const description = () =>
    document.querySelector<HTMLTextAreaElement>('[aria-label="Collection description"]');
  await fill(description(), 'Unsaved edits');
  await choose(labelled('Active environment'), 'e');
  await click(button('Import'));
  const file = new File(['{}'], 'harbor.postman_collection.json');
  const picker = labelled('Definition file');
  Object.defineProperty(picker, 'files', { value: [file] });
  await act(async () => {
    picker?.dispatchEvent(new Event('change', { bubbles: true }));
  });
  expect(find('api-import')[0]?.textContent).toContain(file.name);
  expect(button('Choose files')).toBeUndefined();
  expect(button('Preview import')?.disabled).toBe(false);
  const more = labelled('Definition file');
  const otherFile = new File(['{}'], 'harbor.yaml');
  Object.defineProperty(more, 'files', { value: [otherFile] });
  await act(async () => {
    more?.dispatchEvent(new Event('change', { bubbles: true }));
  });
  await click(labelled(`Remove ${file.name}`));
  expect(find('api-import')[0]?.textContent).not.toContain(file.name);
  expect(button('Preview import')?.disabled).toBe(false);
  await click(labelled(`Remove ${otherFile.name}`));
  expect(button('Choose files')).toBeDefined();
  expect(button('Preview import')?.disabled).toBe(true);
  await click(tab('Paste text'));
  const paste = () => document.querySelector<HTMLTextAreaElement>('[aria-label="API definition"]');
  await fill(paste(), command);
  await click(tab('Migrate from Postman'));
  expect(button('Choose folder')).toBeDefined();
  await click(tab('Paste text'));
  expect(paste()?.value).toBe(command);
  await click(button('Preview import'));
  await attached();
  expect(inputs).toEqual([command]);
  await click(button('Back'));
  await fill(paste(), '');
  await click(button('Cancel'));
  async function preview() {
    await previewFiles([
      new File(['fleet'], 'fleet.json'),
      new File(['bay'], 'bay.json'),
      new File(['bad'], 'bad.txt'),
    ]);
    // What is secondary stays behind Details until it is asked for.
    expect(find('api-import')[0]?.textContent).toContain('1 warning');
    expect(find('api-import')[0]?.textContent).not.toContain('Skipped scripts.');
    expect(find('api-import')[0]?.textContent).toContain('Already here as Fleet.');
    expect(find('api-import')[0]?.textContent).toContain('Same name as Bay');
    expect(find('api-import')[0]?.textContent).toContain('Bay (2)');
    expect(find('api-import')[0]?.textContent).toContain('2 of 2 selected');
    await click(button('Details'));
    expect(find('api-import')[0]?.textContent).toContain('Skipped scripts.');
    expect(find('api-import')[0]?.textContent).toContain('Saved examples (1)');
    expect(find('api-import')[0]?.textContent).toContain('Requires access');
    expect(find('api-import')[0]?.textContent).toContain('Request order changed');
    await click(
      document.querySelectorAll<HTMLElement>(
        '[data-group="Details"] button[aria-expanded="false"]',
      )[0],
    );
    expect(find('api-import')[0]?.textContent).toContain('Local variable only: host');
    expect(find('api-import')[0]?.textContent).not.toContain('local-canary');
    expect(button('Add to workspace')?.disabled).toBe(true);
  }
  await preview();
  await choose(labelled('Destination workspace'), 'east');
  await attached();
  expect(JSON.parse(plans.at(-1) ?? '{}').workspace).toEqual({ collections: [], environments: [] });
  await click(button('Cancel'));
  expect(description()?.value).toBe('Unsaved edits');
  await preview();
  await click(document.querySelector<HTMLElement>('[role="checkbox"]') ?? undefined);
  await click(button('Add to workspace'));
  expect(button('Bay (2)')).toBeDefined();
  expect(button('Fleet')).toBeDefined();
  await click(button('Undo import'));
  expect(button('Bay (2)')).toBeUndefined();
  expect(description()?.value).toBe('Unsaved edits');
  await preview();
  await click(document.querySelector<HTMLElement>('[role="checkbox"]') ?? undefined);
  await click(radio('Merge'));
  expect(find('api-import')[0]?.textContent).toContain('Adds 0 requests and 1 variable');
  await click(button('Add to workspace'));
  expect(description()?.value).toBe('Unsaved edits');
  await click(button('Undo import'));
  await preview();
  await click(document.querySelector<HTMLElement>('[role="checkbox"]') ?? undefined);
  await click(radio('Skip'));
  expect(button('Add to workspace')?.disabled).toBe(true);
  await click(radio('Replace'));
  await click(
    labelled('Import Bay from 2. bay.json')?.querySelector<HTMLElement>('[value="skip"]') ??
      undefined,
  );
  expect(find('api-import')[0]?.textContent).toContain('1 of 2 selected');
  expect(find('api-import')[0]?.textContent).toContain(
    'Overwrites Fleet, including your local edits. You can undo the import until you edit it.',
  );
  await click(radio('Replace'));
  expect(writes).toEqual([]);
  await click(button('Apply replacements'));
  expect(description()?.value).toBe('Incoming');
  expect(document.body.textContent).toContain(
    '2 replaced, 0 skipped, 1 unsupported, 1 failed, 2 preserved inertly, 1 requires access',
  );
  await click(button('Copy report'));
  const report = platform.pasteboard[0] ?? '';
  expect(report).not.toMatch(/local-canary|Ships|Bay|fleet\.json|bad\.txt/);
  expect(JSON.parse(report).entries).toMatchObject([
    {
      entry: 1,
      disabledScriptMarkers: { count: 2, status: 'Preserved inertly' },
      items: [{ action: 'replace', matchKind: 'postmanId' }],
    },
    { entry: 2, items: [{ action: 'replace', matchKind: 'name' }] },
    { entry: 3, failed: true },
  ]);
  await click(button('Copy Postman v2.1 template'));
  expect(JSON.parse(platform.pasteboard[1] ?? '')).toMatchObject({
    info: { name: 'API templates' },
  });
  await click(button('Import details'));
  expect(find('api-import-report')[0]?.textContent).toContain('Disabled scripts (2)');
  await click(button('Done'));
  expect(find('api-import-report')).toHaveLength(0);
  expect(plans.join('')).not.toContain('local-canary');
  expect(document.body.textContent).not.toContain('local-canary');
  expect(writes).toEqual([]);
  await click(button('Save all'));
  expect(writes[0]?.workspaces[0]).toMatchObject({
    collections: [{ id: 'c', name: 'Ships', requests: [{ id: 'consume' }, { id: 'capture' }] }],
    environments: [{ id: 'e', variables: [] }],
  });
  await fill(description(), 'More recent edits');
  await click(button('Undo import'));
  expect(description()?.value).toBe('More recent edits');
  expect(document.body.textContent).toContain('Undo would discard your edits');
  await fill(description(), 'Incoming');
  await click(button('Undo import'));
  expect(description()?.value).toBe('Unsaved edits');
  expect(labelled('Active environment')).toMatchObject({ value: 'e' });
  await click(button('Save all'));
  expect(writes[1]).toMatchObject({
    revision: 4,
    workspaces: [
      { ...workspace, collections: [{ ...collection, description: 'Unsaved edits' }] },
      other,
    ],
  });
  await preview();
  await click(document.querySelector<HTMLElement>('[role="checkbox"]') ?? undefined);
  await click(radio('Replace'));
  await click(button('Apply replacements'));
  await click(button('Save all'));
  expect(writes).toHaveLength(2);
  expect(document.body.textContent).toContain('Cannot keep undo for the latest import.');
  expect(button('Undo import')).toBeDefined();
  await click(button('Save all without import undo'));
  expect(writes[2]?.revision).toBe(5);
  expect(writes[2]?.importUndo).toBeUndefined();
  expect(writes[2]?.workspaces[0]?.collections[0]?.name).toBe('Ships');
  expect(button('Undo import')).toBeUndefined();
  expect(calls.some((args) => args.includes('send'))).toBe(false);
});

test('migration roundtrip plans each destination separately and undoes both in one save', async () => {
  const env = (name: string) => ({ id: name, name, variables: [] });
  const workspaces = ['West', 'East'].map((name) => ({
    id: name,
    name,
    collections: [],
    environments: [env(`${name} local`)],
  }));
  const writes: ApiLibrary[] = [];
  const plans: ApiPlanInput[] = [];
  const chosen: string[][] = [];
  const definition = (name: string) => {
    if (name === 'Empty')
      return {
        sourceKind: 'Workspace',
        collections: [],
        environments: [],
        warnings: ['This Postman index lists no resources.'],
      };
    if (name === 'Index')
      return {
        collections: [],
        environments: [],
        warnings: [],
        sourceKind: 'Workspace',
        references: [
          { kind: 'Environment', status: 'In export', file: 2 },
          { kind: 'Collection', status: 'Missing' },
          { kind: 'Monitor', status: 'Unsupported' },
          { kind: 'Environment', status: 'Requires access' },
        ],
      };
    return {
      collections: [],
      sourceKind: 'Environment',
      environments: [
        name === 'Bay'
          ? {
              ...env(name),
              postmanId: 'opaque-id',
              variables: [{ key: 'login', value: '', enabled: false, description: '' }],
            }
          : env(name),
      ],
      credentialVariables: name === 'Port' ? ['login'] : [],
      warnings: [],
    };
  };
  let saved: ApiLibrary = { revision: 3, activeWorkspace: 'West', workspaces };
  const { bridge } = fakeBridge({
    'api list': () => envelope(saved),
    'api archive': (_, input) => {
      const { files } = JSON.parse(input ?? '');
      chosen.push(files.map(({ file }: { file: string }) => file));
      return envelope(
        files.map(({ file, text }: { file: string; text: string }) => ({
          file,
          data: definition(JSON.parse(text).name),
        })),
      );
    },
    'api plan': (_, input) => {
      const plan = JSON.parse(input ?? '{}') as ApiPlanInput;
      plans.push(plan);
      if (plans.length === 1 && plan.incoming.environments.length === 2)
        return failure('Interrupted preview');
      return envelope(
        plan.incoming.environments.map(({ id, name }) => ({
          id,
          name,
          action: 'copy',
          matchKind: 'new',
          targetId: null,
          requestIds: {},
        })),
      );
    },
    'api save': (_, input) => {
      const library = JSON.parse(input ?? '{}') as ApiLibrary;
      writes.push(library);
      const revision = library.revision + 1;
      saved = {
        ...library,
        revision,
        importUndo: library.importUndo && { ...library.importUndo, revision },
      };
      return envelope(saved);
    },
  });
  const platform = fakePlatform();
  await renderWithMesa(
    <ApiStudioScreen projects={[]} sessions={[]} onFile={() => {}} onSession={() => {}} />,
    bridge,
    platform,
  );
  await attached();
  const file = (name: string) => new File([JSON.stringify({ name, values: [] })], `${name}.json`);
  const port = file('Port');
  Object.defineProperty(port, 'webkitRelativePath', { value: 'Export/West/Port.json' });
  const bay = file('Bay');
  const index = file('Index');
  Object.defineProperty(bay, 'webkitRelativePath', { value: 'Export/East/Bay.json' });
  Object.defineProperty(index, 'webkitRelativePath', { value: 'Export/East/index.json' });
  const empty = file('Empty');
  Object.defineProperty(empty, 'webkitRelativePath', { value: 'Export/West/empty.json' });
  await previewFiles([port, bay, index, empty]);
  // One call reads them all, so each can name the others.
  expect(chosen).toEqual([
    [
      'Export/West/Port.json',
      'Export/East/Bay.json',
      'Export/East/index.json',
      'Export/West/empty.json',
    ],
  ]);
  expect(document.body.textContent).toContain('Interrupted preview');
  expect(writes).toHaveLength(0);
  await click(button('Try again'));
  await attached();
  expect(document.body.textContent).toContain('Missing');
  expect(document.body.textContent).toContain('This Postman index lists no resources.');
  expect(document.body.textContent).not.toContain('No definitions found.');
  expect(document.body.textContent).toContain('Requires access');
  expect(plans.at(-1)?.incoming.environments).toEqual([
    env('Port'),
    { ...env('Bay'), postmanId: 'opaque-id', variables: [{ key: 'login' }] },
  ]);
  plans.length = 0;
  await choose(labelled('Destination for folder East'), 'East');
  await attached();
  expect(plans).toHaveLength(2);
  for (const [local, incoming] of [
    ['West local', 'Port'],
    ['East local', 'Bay'],
  ] as const) {
    expect(plans).toContainEqual(
      expect.objectContaining({
        workspace: { collections: [], environments: [env(local)] },
        incoming: {
          collections: [],
          environments: [
            incoming === 'Bay'
              ? { ...env('Bay'), postmanId: 'opaque-id', variables: [{ key: 'login' }] }
              : env(incoming),
          ],
        },
      }),
    );
  }
  await click(button('Copy preview report'));
  expect(writes).toHaveLength(0);
  const report = platform.pasteboard[0] ?? '';
  expect(report).not.toMatch(/opaque-id|canary|East|Bay|Port/);
  expect(JSON.parse(report).entries).toMatchObject([
    { entry: 1, destination: 1 },
    { entry: 2, destination: 2 },
    {
      entry: 3,
      destination: 2,
      references: [
        { file: 2 },
        { status: 'Missing' },
        { status: 'Unsupported' },
        { status: 'Requires access' },
      ],
    },
    { entry: 4, destination: 1, failed: false },
  ]);
  await click(button('Add to 2 workspaces'));
  expect(writes).toHaveLength(0);
  await click(button('Save all'));
  expect(writes).toHaveLength(1);
  expect(writes[0]?.workspaces).toMatchObject([
    { id: 'West', environments: [env('West local'), env('Port')] },
    {
      id: 'East',
      environments: [
        env('East local'),
        { ...env('Bay'), variables: [{ key: 'login', value: '', enabled: false }] },
      ],
    },
  ]);
  await click(labelled('Reload library'));
  await attached();
  expect(button('Saved import')).toBeDefined();
  expect(document.body.textContent).toContain('Undo affects all 2 workspaces.');
  await click(button('Undo import'));
  await click(button('Save all'));
  expect(writes).toHaveLength(2);
  expect(writes[1]).toMatchObject({ revision: 4, workspaces });
  expect(writes[1]?.importUndo).toBeUndefined();
});
