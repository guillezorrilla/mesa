// @vitest-environment happy-dom
import type { ApiLibrary } from '@mesa/core/browser';
import { act } from 'react';
import { expect, test } from 'vitest';
import {
  button,
  click,
  envelope,
  failure,
  fakeBridge,
  labelled,
  menuItems,
  press,
  renderWithMesa,
} from '@/lib/testing';
import { initialSettings } from './editor/settings';
import { StudioTabs } from './StudioHeader';
import { type Studio, useStudio } from './useStudio';

test('unsaved request tabs confirm independently and clear on revert or successful save', async () => {
  const first = {
    id: 'a',
    name: 'First',
    method: 'GET',
    url: 'https://example.invalid',
    folder: '',
    description: '',
    body: '',
    headers: [],
    settings: initialSettings,
  };
  const library: ApiLibrary = {
    revision: 1,
    activeWorkspace: 'main',
    workspaces: [
      {
        id: 'main',
        name: 'Main',
        collections: [
          {
            id: 'c',
            name: 'Fleet',
            description: '',
            variables: [],
            requests: [first, { ...first, id: 'b', name: 'Second' }],
          },
        ],
        environments: [],
        view: { current: 'a', tabs: ['a', 'b'] },
      },
    ],
  };
  let studio!: Studio;
  function Screen() {
    studio = useStudio(library);
    return <StudioTabs studio={studio} toggleLibrary={() => {}} create={() => {}} />;
  }
  let fail = true;
  const { bridge } = fakeBridge({
    'api save': () => (fail ? failure('Offline') : envelope({ ...library, revision: 2 })),
  });
  await renderWithMesa(<Screen />, bridge);
  const selected = () => labelled('Open requests')?.querySelector('[aria-selected=true]');
  await press(selected(), 'End');
  expect(selected()?.textContent).toContain('Second');
  expect(labelled('Close First')?.getAttribute('tabindex')).toBe('-1');
  expect(labelled('Close Second')?.getAttribute('tabindex')).toBe('0');
  await press(selected(), 'ArrowLeft');
  expect(selected()?.textContent).toContain('First');
  const marker = (name: string) => labelled(`Close ${name}`)?.getAttribute('aria-description');
  const draft = { ...first, body: 'draft' };
  await act(async () => studio.change(draft));
  expect(marker('First')).toBe('Unsaved changes');
  expect(marker('Second')).toBeNull();
  await act(async () =>
    studio.change({ ...first, checks: [], params: [], runnerHooks: { waitMs: 0 } }),
  );
  expect(marker('First')).toBeNull();
  await click(labelled('Close Second'));
  expect(studio.tabs.map((r) => r.id)).toEqual(['a']);
  await act(async () => studio.change(draft));
  await act(async () => studio.create('request', 'Third'));
  expect(marker('Third')).toBe('Unsaved changes');
  await click(labelled('Close First'));
  await click(button('Cancel'));
  expect(marker('First')).toBe('Unsaved changes');
  await click(labelled('Close First'));
  await click(button('Close tab'));
  expect(studio.tabs.map((r) => r.name)).toEqual(['Third']);
  await act(async () => studio.open(first));
  expect(studio.request?.body).toBe('draft');
  await act(async () => studio.save());
  expect(marker('First')).toBe('Unsaved changes');
  fail = false;
  await act(async () => studio.save());
  expect(marker('First')).toBeNull();
  expect(marker('Third')).toBeNull();
});

test('a tab’s menu acts on it, and Command S saves that request alone', async () => {
  const row = (id: string, name: string) => ({
    id,
    name,
    method: 'GET',
    url: 'https://example.invalid',
    folder: '',
    description: '',
    body: '',
    headers: [],
    settings: initialSettings,
  });
  const requests = [row('a', 'First'), row('b', 'Second')];
  const collection = { id: 'c', name: 'Fleet', description: '', variables: [], requests };
  const library: ApiLibrary = {
    revision: 1,
    activeWorkspace: 'main',
    workspaces: [
      {
        id: 'main',
        name: 'Main',
        collections: [collection],
        environments: [],
        view: { current: 'a', tabs: ['a', 'b'] },
      },
    ],
  };
  let studio!: Studio;
  function Screen() {
    studio = useStudio(library);
    return (
      <div data-api-studio="">
        <StudioTabs
          studio={studio}
          toggleLibrary={() => {}}
          create={() => studio.create('request', 'Third')}
        />
      </div>
    );
  }
  const saves: ApiLibrary[] = [];
  const { bridge } = fakeBridge({
    'api save': (_, input) => {
      const next = JSON.parse(input ?? '') as ApiLibrary;
      saves.push(next);
      return envelope({ ...next, revision: next.revision + 1 });
    },
  });
  await renderWithMesa(<Screen />, bridge);
  const stored = () =>
    saves.at(-1)?.workspaces[0]?.collections[0]?.requests.map(({ name, body }) => [name, body]);
  const open = (name: string) =>
    act(async () => {
      labelled(`Close ${name}`)?.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true }));
    });
  const item = (name: string) =>
    menuItems().find((each) => each.textContent?.startsWith(name)) ?? undefined;

  await act(async () => studio.change({ ...row('a', 'First'), body: 'one' }));
  await act(async () => studio.open(requests[1] ?? row('b', 'Second')));
  await act(async () => studio.change({ ...row('b', 'Second'), body: 'two' }));
  await press(document.body, 's', { metaKey: true });
  expect(stored()).toEqual([
    ['First', ''],
    ['Second', 'two'],
  ]);
  expect(studio.dirty).toBe(true);
  expect(studio.collection?.requests[0]?.body).toBe('one');
  await press(document.body, 's', { metaKey: true });
  expect(saves).toHaveLength(1);

  await open('First');
  await click(item('Save'));
  expect(stored()?.[0]).toEqual(['First', 'one']);
  expect(studio.dirty).toBe(false);

  await open('First');
  await click(item('Duplicate tab'));
  expect(studio.request).toMatchObject({ name: 'First copy', body: 'one' });
  expect(studio.collection?.requests.map((each) => each.name)).toEqual([
    'First',
    'First copy',
    'Second',
  ]);
  await press(document.body, 'w', { metaKey: true });
  await click(button('Cancel'));
  expect(studio.tabs).toHaveLength(3);
  await open('Second');
  await click(item('Close other tabs'));
  await click(button('Close tabs'));
  expect(studio.tabs.map((each) => each.name)).toEqual(['Second']);
  await press(document.body, 't', { metaKey: true });
  expect(studio.request?.name).toBe('Third');
  await open('Second');
  await click(item('Force close all tabs'));
  expect(studio.tabs).toEqual([]);
});
