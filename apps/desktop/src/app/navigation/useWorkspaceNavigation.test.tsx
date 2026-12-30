// @vitest-environment happy-dom
import { act, useState } from 'react';
import { expect, test } from 'vitest';
import { PlaceContext, THIS_MAC } from '@/lib/place/usePlace';
import { fakeBridge, renderWithMesa } from '@/lib/testing';
import { useWorkspaceNavigation } from './useWorkspaceNavigation';

test('unsaved file edits hold back another place until they are discarded', async () => {
  const place = { ...THIS_MAC, guard: { current: undefined as typeof THIS_MAC.guard.current } };
  let nav: ReturnType<typeof useWorkspaceNavigation> | undefined;
  function Workspace() {
    nav = useWorkspaceNavigation({ side: undefined, focus: () => {} });
    return null;
  }
  await renderWithMesa(
    <PlaceContext value={place}>
      <Workspace />
    </PlaceContext>,
    fakeBridge({}).bridge,
  );
  expect(place.guard.current).toBeUndefined();
  await act(async () => nav?.navigate({ kind: 'project', name: 'lantern-cove' }));
  await act(async () => nav?.setFilesDirty(true));
  let gone = 0;
  await act(async () => place.guard.current?.(() => gone++));
  expect([nav?.leaving, gone]).toEqual([true, 0]);
  await act(async () => nav?.cancelPending());
  expect([nav?.leaving, gone]).toEqual([false, 0]);
  await act(async () => place.guard.current?.(() => gone++));
  await act(async () => nav?.discardPending());
  expect([nav?.leaving, gone]).toEqual([false, 1]);
  expect(place.guard.current).toBeUndefined();
});

test('API Studio leaves for its own window to what was open before it, never the company guide', async () => {
  let nav: ReturnType<typeof useWorkspaceNavigation> | undefined;
  let detach: (side: Window) => void = () => {};
  function Workspace() {
    const [side, setSide] = useState<Window>();
    detach = setSide;
    nav = useWorkspaceNavigation({ side, focus: () => {} });
    return null;
  }
  await renderWithMesa(<Workspace />, fakeBridge({}).bridge);
  await act(async () => nav?.navigate({ kind: 'api' }));
  await act(async () => nav?.navigate({ kind: 'company' }));
  await act(async () => nav?.navigate({ kind: 'api' }));
  await act(async () => detach(window));
  expect(nav?.view.kind).toBe('sessions');
});

test('API Studio drafts guard a machine switch and quit while another view is active', async () => {
  const place = { ...THIS_MAC, guard: { current: undefined as typeof THIS_MAC.guard.current } };
  let nav: ReturnType<typeof useWorkspaceNavigation> | undefined;
  function Workspace() {
    nav = useWorkspaceNavigation({ side: undefined, focus: () => {} });
    return null;
  }
  await renderWithMesa(
    <PlaceContext value={place}>
      <Workspace />
    </PlaceContext>,
    fakeBridge({}).bridge,
  );
  await act(async () => nav?.setApiDirty(true));
  await act(async () => nav?.navigate({ kind: 'tasks' }));
  let gone = 0;
  await act(async () => place.guard.current?.(() => gone++));
  expect([nav?.leaving, gone]).toEqual([true, 0]);
  await act(async () => nav?.cancelPending());
  await act(async () => nav?.askFirst?.(() => gone++));
  expect([nav?.leaving, gone]).toEqual([true, 0]);
  await act(async () => nav?.cancelPending());
  await act(async () => nav?.setApiDirty(false));
  expect(place.guard.current).toBeUndefined();
  expect(nav?.askFirst).toBeUndefined();
});
