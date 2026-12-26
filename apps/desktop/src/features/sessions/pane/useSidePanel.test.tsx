// @vitest-environment happy-dom
import { act, useState } from 'react';
import { expect, test } from 'vitest';
import { FileTabsRoot } from '@/features/files/tabs/useFileTabs';
import { fakeBridge, renderWithMesa } from '@/lib/testing';
import { useSidePanel } from './useSidePanel';

test('one panel shows in the column at a time, the ones opened before kept until the pane closes', async () => {
  let side: ReturnType<typeof useSidePanel> | undefined;
  function Probe() {
    side = useSidePanel('aaaaaaaa', 'lantern-cove');
    return null;
  }
  await renderWithMesa(
    <FileTabsRoot>
      <Probe />
    </FileTabsRoot>,
    fakeBridge().bridge,
  );
  const show = (panel: 'crew' | 'files' | 'diff') =>
    act(async () => {
      side?.show(panel);
    });
  await show('files');
  expect(side?.open).toBe('files');
  await show('crew');
  expect(side?.open).toBe('crew');
  expect(side?.current?.kept).toEqual(['files', 'crew']);
  // The diff is a tab of the file area: the column stays as it is.
  await show('diff');
  expect(side?.open).toBe('crew');
  expect(side?.tool).toBe('diff');
  await act(async () => side?.close());
  expect(side?.open).toBeUndefined();
  expect(side?.current).toMatchObject({ panel: 'crew', kept: [] });
});

test('each session keeps its own panel: going back to one reopens what it had open', async () => {
  let side: ReturnType<typeof useSidePanel> | undefined;
  let select: (session: string) => void = () => {};
  function Probe() {
    const [session, setSession] = useState('aaaaaaaa');
    select = setSession;
    side = useSidePanel(session, 'lantern-cove');
    return null;
  }
  await renderWithMesa(
    <FileTabsRoot>
      <Probe />
    </FileTabsRoot>,
    fakeBridge().bridge,
  );
  const run = (step: () => void) =>
    act(async () => {
      step();
    });
  await run(() => side?.show('files'));
  await run(() => side?.show('diff'));
  await run(() => select('bbbbbbbb'));
  expect(side?.open).toBeUndefined();
  expect(side?.tool).toBeUndefined();
  await run(() => select('aaaaaaaa'));
  expect(side?.open).toBe('files');
  expect(side?.tool).toBe('diff');
});
