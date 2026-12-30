// @vitest-environment happy-dom
import { act } from 'react';
import { beforeEach, expect, test } from 'vitest';
import {
  attached,
  button,
  click,
  deferred,
  envelope,
  fakeBridge,
  fakePlatform,
  fakeStudioWindow,
  fill,
  labelled,
  managedRow,
  PROJECTS,
  press,
  renderWithMesa,
  toastTexts,
} from '@/lib/testing';
import { App } from '../App';

beforeEach(() => localStorage.clear());

const request = {
  id: 'r',
  name: 'List ships',
  method: 'POST',
  url: 'http://127.0.0.1:4242/ships',
  folder: '',
  headers: [],
  description: '',
  body: '{}',
  settings: {
    httpVersion: 'Auto',
    verifyTls: true,
    followRedirects: false,
    maxRedirects: 10,
    timeoutMs: 30000,
  },
};
const library = {
  revision: 1,
  workspaces: [
    {
      id: 'w',
      name: 'Local',
      collections: [
        {
          id: 'c',
          name: 'Harbor',
          requests: [request],
          description: '',
          variables: [],
          source: { project: 'lantern-cove', file: 'openapi.yaml', session: 'aaaaaaaa' },
        },
      ],
      environments: [{ id: 'e', name: 'Dock', variables: [] }],
    },
  ],
};
const checkout = '/work/reef';
const changes = [{ path: 'src/routes.ts', index: ' ', workingTree: 'M' }];

/** The App with API Studio in view on its one request, over a window that opens unless `refuse`. */
async function setup({ refuse = false } = {}) {
  const studio = fakeStudioWindow({ refuse });
  const sent = deferred();
  let requestClose: ((event: { preventDefault: () => void }) => void) | undefined;
  let closes = 0;
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () =>
      envelope([managedRow('aaaaaaaa', { worktree: { path: checkout, branch: 'reef' } })]),
    resize: () => envelope({}),
    'git status': () => envelope({ branch: 'reef', changes }),
    'api list': () => envelope(library),
    'api send': () => sent.promise,
    'api investigate': () =>
      envelope({ attachments: [], suggestion: '', revision: 'r1', prompt: null }),
    'api draft': () =>
      envelope({
        collection: {
          id: 'd',
          name: 'Reef draft',
          requests: [{ ...request, id: 'n', name: 'New route' }],
          description: '',
          variables: [],
        },
        versions: { n: 'New route' },
        baselines: { n: { name: 'New route' } },
        owners: { n: 'src/routes.ts' },
        compared: ['src/routes.ts'],
        head: null,
        revision: 'one',
        sources: [{ path: 'src/routes.ts', revision: '12345678' }],
        created: 1,
        changed: 0,
        retired: [],
        warnings: [],
      }),
  });
  const platform = fakePlatform({
    studioWindow: studio.host,
    lifecycle: {
      onCloseRequested: async (handler) => {
        requestClose = handler;
        return () => {};
      },
      close: async () => void closes++,
    },
  });
  const byTestId = await renderWithMesa(<App />, bridge, platform);
  const sidebar = () => click(byTestId('nav-api')[0]);
  await sidebar();
  await attached();
  /** Where Studio is drawn now. */
  const page = () => studio.page() ?? document;
  const find = (label: string) => labelled(label, page());
  const words = (text: string) => button(text, page());
  await click(
    [...page().querySelectorAll<HTMLElement>('aside li button')].find((each) =>
      each.textContent?.includes('List ships'),
    ),
  );
  const detach = async () => {
    await click(find('Open in separate window'));
    await attached();
  };
  return {
    studio,
    sent,
    calls,
    byTestId,
    sidebar,
    page,
    find,
    words,
    detach,
    quit: () => act(async () => requestClose?.({ preventDefault: () => {} })),
    closes: () => closes,
    sends: () => calls.filter((args) => args[1] === 'api' && args[2] === 'send').length,
    /** Whether Mesa's own window shows Studio. */
    embedded: () => !!document.querySelector('main [data-api-studio]'),
  };
}

test('API Studio window: the same live Studio moves out and back, with a request under way', async () => {
  const at = await setup();
  await fill(at.find('Request URL') as HTMLInputElement, 'http://127.0.0.1:4242/edited');
  await click(
    at.page().querySelector<HTMLElement>('[data-api-studio] button[type="submit"]') ?? undefined,
  );
  expect(at.sends()).toBe(1);
  const field = at.find('Request URL');
  const lists = at.calls.filter((args) => args[1] === 'api' && args[2] === 'list').length;

  await at.detach();
  expect(at.studio.page()).toBeDefined();
  expect(at.embedded()).toBe(false);
  // The very field, not a copy of it.
  expect(at.find('Request URL')).toBe(field);
  expect(field?.ownerDocument).toBe(at.studio.page());
  // Mesa's own window went back to its sessions.
  expect(at.byTestId('nav-api')[0]?.getAttribute('aria-current')).not.toBe('page');

  // Once open there is one: the sidebar and another click only bring it forward.
  await at.sidebar();
  expect(at.studio.calls.filter((call) => call === 'open')).toHaveLength(1);
  expect(at.studio.calls.at(-1)).toBe('focus Studio');
  expect(at.embedded()).toBe(false);

  at.sent.resolve(
    envelope({ status: 201, elapsedMs: 9, bytes: 2, headers: [], body: '{}', outcomes: [] }),
  );
  await attached();
  expect(at.find('Response')?.textContent).toContain('201');

  // What is typed there is typed in the one Studio, and its menus open there.
  await fill(at.find('Request URL') as HTMLInputElement, 'http://127.0.0.1:4242/again');
  await click(at.words('Import'));
  expect(at.page().querySelectorAll('[role="dialog"]')).toHaveLength(1);
  expect(document.querySelectorAll('[role="dialog"]')).toHaveLength(0);
  await press(at.page().querySelector('[role="dialog"]'), 'Escape');

  await click(at.words('Return to Mesa'));
  await attached();
  expect(at.studio.page()).toBeUndefined();
  expect(at.embedded()).toBe(true);
  expect(at.find('Request URL')).toBe(field);
  expect((field as HTMLInputElement).value).toBe('http://127.0.0.1:4242/again');
  expect(at.find('Response')?.textContent).toContain('201');
  expect(at.sends()).toBe(1);
  expect(at.calls.some((args) => args[2] === 'save' || args[2] === 'cancel')).toBe(false);
  expect(at.calls.filter((args) => args[1] === 'api' && args[2] === 'list')).toHaveLength(lists);
});

test('API Studio window: its close button brings an open dialog and the Ask AI question back', async () => {
  const at = await setup();
  await click(at.words('Ask AI'));
  await attached();
  await at.detach();
  const goal = () => at.page().querySelector<HTMLTextAreaElement>('#api-ask-goal');
  await fill(goal(), 'Why is it empty?');
  // Its edge is dragged in the window it is drawn in.
  const edge = at.find('Resize Ask AI');
  const was = Number(edge?.getAttribute('aria-valuenow'));
  await act(async () => {
    edge?.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, clientX: 500 }));
    at.studio.page()?.dispatchEvent(new PointerEvent('pointermove', { clientX: 470 }));
    at.studio.page()?.dispatchEvent(new PointerEvent('pointerup'));
  });
  expect(Number(edge?.getAttribute('aria-valuenow'))).toBe(was + 30);
  await click(at.words('Import'));
  await act(async () => at.studio.closeButton());
  // The window's end is heard too, and changes nothing more.
  await act(async () => at.studio.closeButton());
  await attached();
  expect(at.embedded()).toBe(true);
  expect(document.querySelectorAll('[role="dialog"]')).toHaveLength(1);
  expect(at.studio.calls.filter((call) => call === 'close')).toHaveLength(1);
  await press(document.querySelector('[role="dialog"]'), 'Escape');
  await click(at.words('Ask AI'));
  expect(goal()?.value).toBe('Why is it empty?');

  // And it opens again.
  await at.detach();
  expect(at.studio.page()?.querySelector('[data-api-studio]')).toBeTruthy();
});

test('API Studio window: a window that does not open leaves Studio in place and says so', async () => {
  const at = await setup({ refuse: true });
  await fill(at.find('Request URL') as HTMLInputElement, 'http://127.0.0.1:4242/edited');
  await at.detach();
  expect(at.embedded()).toBe(true);
  expect((at.find('Request URL') as HTMLInputElement).value).toBe('http://127.0.0.1:4242/edited');
  expect(toastTexts(at.byTestId)).toEqual([
    'Could not open API Studio in a separate window, so it stays here: macOS opened no window',
  ]);
});

test('API Studio window: closed while it still opens, it is given up in silence and opens again', async () => {
  const at = await setup();
  const slow = document.createElement('link');
  slow.rel = 'stylesheet';
  slow.href = 'http://127.0.0.1:4242/slow.css';
  // Its copy says neither that it loaded nor that it failed.
  slow.cloneNode = () => document.createElement('meta');
  document.head.append(slow);
  await at.detach();
  expect(at.embedded()).toBe(true);
  await act(async () => at.studio.closeButton());
  slow.remove();
  expect(at.studio.page()).toBeUndefined();
  expect(toastTexts(at.byTestId)).toEqual([]);
  await at.detach();
  expect(at.embedded()).toBe(false);
});

test('API Studio window: quitting asks about its unsaved edits, and a cancel keeps both windows', async () => {
  const at = await setup();
  await at.detach();
  await fill(at.find('Request URL') as HTMLInputElement, 'http://127.0.0.1:4242/edited');
  await at.quit();
  const asked = document.querySelector('[role="dialog"], [role="alertdialog"]');
  expect(asked).toBeTruthy();
  await click(
    [...(asked?.querySelectorAll('button') ?? [])].find((b) =>
      /Cancel|Keep|Stay/.test(b.textContent ?? ''),
    ),
  );
  expect(at.closes()).toBe(0);
  expect((at.find('Request URL') as HTMLInputElement).value).toBe('http://127.0.0.1:4242/edited');
  expect(at.studio.page()).toBeDefined();
});

test("API Studio window: a session's draft opens there, and its links open in Mesa's window", async () => {
  const at = await setup();
  await at.detach();
  await click(at.byTestId('sidebar-session')[0]);
  await attached();
  await click(button('Open in API Studio'));
  await attached();
  expect(at.embedded()).toBe(false);
  expect(at.studio.calls.at(-1)).toBe('focus Studio');
  expect(at.studio.page()?.body.textContent).toContain('Reef draft');

  await click(at.words('Source session'));
  expect(at.studio.calls.at(-1)).toBe('focus Mesa');
  expect(at.studio.page()?.querySelector('[data-api-studio]')).toBeTruthy();
});
