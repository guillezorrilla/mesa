// @vitest-environment happy-dom
import type { ShownFile } from '@mesa/core';
import { act } from 'react';
import { expect, test, vi } from 'vitest';
import { click, envelope, fakeBridge, renderWithMesa } from '@/lib/testing';
import { FileViewer } from './FileViewer';

const file = (more: Partial<ShownFile>): ShownFile => ({
  checkout: { project: 'lantern-cove', path: '/src/lantern-cove', registered: true },
  path: 'docs/chart.png',
  kind: 'image',
  type: 'image/png',
  size: 2048,
  ...more,
});
const place = { current: null };
const labelled = (label: string) =>
  document.querySelector<HTMLElement>(`[aria-label="${label}"]`) ?? undefined;
const button = (text: string) =>
  [...document.querySelectorAll('button')].find((each) => each.textContent?.includes(text));

test('an image zooms by its buttons, the keys and Control with the wheel, and goes back to fit', async () => {
  const { bridge, calls } = fakeBridge({
    'files copy': () => envelope({ path: 'docs/chart.png' }),
  });
  await renderWithMesa(
    <FileViewer file={file({ bytes: btoa('png') })} place={place} onLoadAnyway={vi.fn()} />,
    bridge,
  );
  const shown = () =>
    document.querySelector<HTMLElement>('[title="Fit"], [title="Show at its own size"]') ??
    undefined;
  expect(document.querySelector<HTMLImageElement>('img[alt="chart.png"]')?.src).toMatch(/^blob:/);
  expect(shown()?.textContent).toBe('100%');
  await click(labelled('Zoom in'));
  expect(shown()?.textContent).toBe('125%');
  await act(async () =>
    window.dispatchEvent(new KeyboardEvent('keydown', { key: '-', metaKey: true })),
  );
  expect(shown()?.textContent).toBe('100%');
  // The tests' own WheelEvent has no keys.
  const wheel = Object.assign(new MouseEvent('wheel', { ctrlKey: true, cancelable: true }), {
    deltaY: -10,
  });
  await act(async () => labelled('chart.png')?.dispatchEvent(wheel));
  expect(wheel.defaultPrevented).toBe(true);
  expect(shown()?.textContent).toBe('111%');
  await click(shown());
  expect(shown()?.title).toBe('Show at its own size');
  await click(labelled('Copy image'));
  expect(calls.at(-1)?.slice(1)).toEqual([
    'files',
    'copy',
    '--checkout',
    '/src/lantern-cove',
    '--image',
    '--',
    'lantern-cove',
    'docs/chart.png',
  ]);
});

test('a large file waits to be asked for, and another binary is a card', async () => {
  const onLoadAnyway = vi.fn();
  const { bridge } = fakeBridge();
  const byTestId = await renderWithMesa(
    <FileViewer
      file={file({ size: 60 * 1024 * 1024 })}
      place={place}
      onLoadAnyway={onLoadAnyway}
    />,
    bridge,
  );
  expect(document.querySelector('img')).toBeNull();
  await click(button('Show this large image'));
  expect(onLoadAnyway).toHaveBeenCalled();
  expect(byTestId('file-card')[0]?.textContent).toContain('chart.png');
});

test('a sound has the player, and one that does not play says so and opens in its app', async () => {
  const { bridge, calls } = fakeBridge({ 'files launch': () => envelope({}) });
  const bell = file({ path: 'bell.flac', kind: 'audio', type: 'audio/flac', bytes: btoa('fLaC') });
  await renderWithMesa(<FileViewer file={bell} place={place} onLoadAnyway={vi.fn()} />, bridge);
  await vi.waitFor(() => expect(document.querySelector('audio')?.controls).toBe(true));
  await act(async () => document.querySelector('audio')?.dispatchEvent(new Event('error')));
  expect(document.querySelector('[role=alert]')?.textContent).toContain('cannot be played here');
  await click(button('Open in default app'));
  expect(calls.at(-1)?.slice(1, 3)).toEqual(['files', 'launch']);
});
