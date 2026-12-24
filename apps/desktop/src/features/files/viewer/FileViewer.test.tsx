// @vitest-environment happy-dom
import type { ShownFile } from '@mesa/core';
import { expect, test, vi } from 'vitest';
import { click, envelope, fakeBridge, renderWithMesa } from '@/lib/testing';
import { FileViewer } from './FileViewer';

const file = (more: Partial<ShownFile>): ShownFile => ({
  checkout: { project: 'lantern-cove', path: '/src/lantern-cove', registered: true },
  path: 'docs/chart.svg',
  kind: 'image',
  type: 'image/svg+xml',
  size: 2048,
  ...more,
});
const SVG = btoa('<svg xmlns="http://www.w3.org/2000/svg"><script>window.ran = 1</script></svg>');

test('an SVG is drawn by an img, never put in the page', async () => {
  const { bridge, calls } = fakeBridge({
    'files copy': () => envelope({ path: 'docs/chart.svg' }),
  });
  await renderWithMesa(
    <FileViewer file={file({ bytes: SVG })} onLoadAnyway={vi.fn()} onSource={vi.fn()} />,
    bridge,
  );
  expect(document.querySelector<HTMLImageElement>('img[alt="chart.svg"]')?.src).toMatch(/^blob:/);
  expect(document.querySelector('svg script')).toBeNull();
  await click(document.querySelector<HTMLElement>('[aria-label="Copy image"]') ?? undefined);
  expect(calls.at(-1)?.slice(1)).toEqual([
    'files',
    'copy',
    '--checkout',
    '/src/lantern-cove',
    '--image',
    '--',
    'lantern-cove',
    'docs/chart.svg',
  ]);
});

test('a large image waits to be asked for, and another binary is a card', async () => {
  const onLoadAnyway = vi.fn();
  const { bridge } = fakeBridge();
  const byTestId = await renderWithMesa(
    <FileViewer
      file={file({ size: 60 * 1024 * 1024 })}
      onLoadAnyway={onLoadAnyway}
      onSource={vi.fn()}
    />,
    bridge,
  );
  expect(document.querySelector('img')).toBeNull();
  await click(
    [...document.querySelectorAll('button')].find((each) =>
      each.textContent?.includes('Show this large image'),
    ),
  );
  expect(onLoadAnyway).toHaveBeenCalled();
  expect(byTestId('file-card')[0]?.textContent).toContain('chart.svg');
});
