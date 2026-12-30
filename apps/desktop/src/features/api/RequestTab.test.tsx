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
