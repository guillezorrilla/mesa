// @vitest-environment happy-dom
import { act } from 'react';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import type { BrowserHost, PreviewWants } from '@/lib/bridge/platform';
import {
  button,
  click,
  envelope,
  failure,
  fakeBridge,
  fakePlatform,
  renderWithMesa,
} from '@/lib/testing';
import { SessionFilesContext } from '../../../pane/files/sessionFiles';
import { BrowserPanel } from '../BrowserPanel';

const PAGE = { project: 'lantern-cove', checkout: '/w/reef', path: 'docs/tides.html' };
const named = (label: string) =>
  document.querySelector<HTMLElement>(`[aria-label="${label}"]`) ?? undefined;

beforeEach(() => void vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] }));
afterEach(() => void vi.useRealTimers());

async function shown(
  state = (): { path: string; asked: string[] } => {
    throw new Error('the preview is closed');
  },
) {
  const log: string[] = [];
  let goTo: (event: { session: string; path: string }) => void = () => {};
  let ask: (event: { session: string; wants: PreviewWants }) => void = () => {};
  const browser: BrowserHost = {
    ...fakePlatform().browser,
    open: async (_, url) => {
      log.push(`open ${url}`);
      return 'browser-test';
    },
    preview: async (_, page) => void log.push(`preview ${page.path}`),
    allow: async (_, folder) => void log.push(`allow ${folder}`),
    reload: async () => void log.push('reload'),
    close: async () => void log.push('close'),
    back: async () => void log.push('back'),
    previewState: async () => state(),
    onPreviewPage: async (listener) => {
      goTo = listener;
      return () => {};
    },
    onWants: async (listener) => {
      ask = listener;
      return () => {};
    },
  };
  let revision = 'a';
  let gone = false;
  const { bridge, calls } = fakeBridge({
    'files preview': (args) =>
      gone
        ? failure('docs/tides.html not found', 'not_found')
        : envelope({ checkout: {}, path: args.at(-1), folder: 'docs', revision }),
    'review responses': () => envelope({ rows: [], reviews: [], truncated: false }),
    'browser clear': () => envelope({ cleared: true }),
  });
  const files = {
    session: 'aaaaaaaa',
    open: vi.fn(),
    follow: vi.fn(),
    web: vi.fn(),
    preview: vi.fn(),
    previewNamed: vi.fn(),
  };
  const platform = fakePlatform({ browser });
  await renderWithMesa(
    <SessionFilesContext value={files}>
      <BrowserPanel sessionId="aaaaaaaa" target={{ preview: PAGE }} />
    </SessionFilesContext>,
    bridge,
    platform,
  );
  return {
    log,
    calls,
    files,
    platform,
    wants: (kind: PreviewWants['kind'], value: string, session = 'aaaaaaaa') =>
      act(async () => ask({ session, wants: { kind, value } })),
    goTo: (path: string) => act(async () => goTo({ session: 'aaaaaaaa', path })),
    disk: (next: { revision?: string; gone?: boolean }) => {
      revision = next.revision ?? revision;
      gone = next.gone ?? false;
      return act(() => vi.advanceTimersByTimeAsync(2000));
    },
  };
}
const asked = () => document.querySelector('[role=alert]')?.textContent;

test('an HTML file shows in the native view and is loaded again when it changes on disk', async () => {
  const { log, calls, disk, files, platform } = await shown();
  expect(calls).toContainEqual([
    '--json',
    'files',
    'preview',
    '--checkout',
    '/w/reef',
    '--',
    'lantern-cove',
    'docs/tides.html',
  ]);
  expect(log).toEqual(['preview docs/tides.html']);
  await disk({});
  expect(log).toHaveLength(1);
  await disk({ revision: 'b' });
  expect(log.at(-1)).toBe('reload');
  await click(named('Reload from disk'));
  expect(log).toHaveLength(3);
  await click(named('Open source'));
  expect(files.open).toHaveBeenCalledWith('aaaaaaaa', { path: PAGE.path }, { in: 'mesa' });
  await click(named('Copy path'));
  expect(platform.pasteboard).toEqual([PAGE.path]);
  // Nothing of the web page's tools acts on it.
  expect(named('Browser address')).toBeUndefined();
  await disk({ gone: true });
  expect(asked()).toContain('not found');
});

test('a folder outside its own is allowed by the person alone, a link asked about before it opens', async () => {
  const { log, files, wants } = await shown();
  await wants('folder', 'shared', 'bbbbbbbb');
  expect(asked()).toBeUndefined();
  await wants('folder', 'shared');
  await wants('folder', 'shared');
  await wants('link', 'https://tide.test/');
  expect(asked()).toContain('shared');
  await click(button('Do not allow'));
  expect(log).toEqual(['preview docs/tides.html']);
  expect(asked()).toContain('https://tide.test/');
  expect(files.web).not.toHaveBeenCalled();
  await click(button('Open'));
  expect(files.web).toHaveBeenCalledWith('https://tide.test/');
  await wants('folder', '');
  expect(asked()).toContain('the top folder');
  await click(button('Allow this folder'));
  expect(log.at(-1)).toBe('allow ');
  expect(asked()).toBeUndefined();
});

test('a link to another of its pages takes the tools along, and Back returns', async () => {
  const { log, disk, files, goTo } = await shown();
  expect(named('Back')).toBeUndefined();
  await goTo('docs/more.html');
  await click(named('Open source'));
  expect(files.open).toHaveBeenCalledWith('aaaaaaaa', { path: 'docs/more.html' }, { in: 'mesa' });
  expect(log).toHaveLength(1);
  await disk({ revision: 'b' });
  expect(log.at(-1)).toBe('reload');
  await click(named('Back'));
  expect(log.at(-1)).toBe('back');
});

test('a folder asked for while the panel was hidden is asked about when it is back', async () => {
  await shown(() => ({ path: PAGE.path, asked: ['shared'] }));
  expect(asked()).toContain('shared');
  await click(button('Do not allow'));
  expect(asked()).toBeUndefined();
});

test('closing the preview gives the browser back', async () => {
  const { log } = await shown();
  await click(named('Close preview'));
  expect(log.at(-1)).toBe('close');
  expect(named('Browser address')).toBeDefined();
});
