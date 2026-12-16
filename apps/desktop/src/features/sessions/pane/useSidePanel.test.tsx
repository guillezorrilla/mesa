// @vitest-environment happy-dom
import { act, useState } from 'react';
import { expect, test } from 'vitest';
import { fakeBridge, renderWithMesa } from '@/lib/testing';
import { useSidePanel } from './useSidePanel';

test('one side panel shows at a time, the ones opened before kept until the pane closes', async () => {
  let side: ReturnType<typeof useSidePanel> | undefined;
  function Probe() {
    side = useSidePanel('aaaaaaaa');
    return null;
  }
  await renderWithMesa(<Probe />, fakeBridge().bridge);
  const show = (panel: 'review' | 'browser' | 'diff') =>
    act(async () => {
      side?.show(panel);
    });
  await show('review');
  expect(side?.open).toBe('review');
  await show('diff');
  expect(side?.open).toBe('diff');
  expect(side?.current?.kept).toEqual(['review', 'diff']);
  await act(async () => side?.close());
  expect(side?.open).toBeUndefined();
  expect(side?.current).toMatchObject({ panel: 'diff', kept: [] });
});

test('each session keeps its own panel: going back to one reopens what it had open', async () => {
  let side: ReturnType<typeof useSidePanel> | undefined;
  let select: (session: string) => void = () => {};
  function Probe() {
    const [session, setSession] = useState('aaaaaaaa');
    select = setSession;
    side = useSidePanel(session);
    return null;
  }
  await renderWithMesa(<Probe />, fakeBridge().bridge);
  const run = (step: () => void) =>
    act(async () => {
      step();
    });
  await run(() => side?.show('diff'));
  await run(() => select('bbbbbbbb'));
  expect(side?.open).toBeUndefined();
  await run(() => select('aaaaaaaa'));
  expect(side?.open).toBe('diff');
});
