// @vitest-environment happy-dom
import { botUri, sessionUri } from '@mesa/core/browser';
import { act, useState } from 'react';
import { expect, test } from 'vitest';
import { MesaRoot } from '@/lib/bridge/MesaRoot';
import type { Bridge } from '@/lib/client';
import {
  attached,
  click,
  deferred,
  envelope,
  failure,
  fakeBridge,
  fakePlatform,
  PROJECTS,
  renderWithMesa,
  testBot,
  testBotDetail,
  toastTexts,
} from '@/lib/testing';
import { shownEditor } from '@/lib/testing/editor';
import { App } from '../App';

const lookups = (calls: string[][]) => calls.filter((args) => args[1] === 'show');
const guidance = () => document.querySelector('[data-testid="mesa-link-guidance"]')?.textContent;
const selected = () => document.querySelector('[data-testid="selected-session"]')?.textContent;

test('a startup encoded session link waits for active profile information then uses the existing CLI show seam', async () => {
  const profile = deferred();
  const name = "coast!'()* /? #🐚";
  const { bridge, calls } = fakeBridge({
    profile: () => profile.promise,
    show: () => envelope({ id: 'aaaaaaaa' }),
  });
  const byTestId = await renderWithMesa(
    <App />,
    bridge,
    fakePlatform({
      deepLinks: {
        current: async () => [sessionUri('aaaaaaaa', name)],
        onOpen: async () => () => {},
      },
    }),
  );
  expect(lookups(calls)).toEqual([]);
  expect(byTestId('projects-screen')).toHaveLength(0);
  await act(async () => profile.resolve(envelope({ profile: name, dir: '/h/invented-profile' })));
  expect(lookups(calls)).toEqual([['--json', 'show', '--full', '--', 'aaaaaaaa']]);
  expect(selected()).toContain('aaaaaaaa');
  expect(guidance()).toBeUndefined();
  expect(toastTexts(byTestId)).toEqual([]);
});

test('a qualified mismatch never looks up the active same-id record or enters cloning', async () => {
  const { bridge, calls } = fakeBridge({
    profile: () => envelope({ profile: 'second', dir: '/h/second' }),
    show: () => envelope({ id: 'aaaaaaaa' }),
  });
  const byTestId = await renderWithMesa(
    <App />,
    bridge,
    fakePlatform({
      deepLinks: {
        current: async () => [sessionUri('aaaaaaaa', 'first')],
        onOpen: async () => () => {},
      },
    }),
  );
  expect(guidance()).toContain('profile first');
  expect(lookups(calls)).toEqual([]);
  expect(calls.some((args) => args.includes('--profile'))).toBe(false);
  expect(selected()).toBeUndefined();
  expect(byTestId('projects-screen')).toHaveLength(0);
  expect(toastTexts(byTestId)).toEqual([]);
});

test('live bare links use only the active profile, unknown and malformed links stay quiet, and cloning still waits for confirmation', async () => {
  let opened: (urls: string[]) => void = () => {};
  const { bridge, calls } = fakeBridge({
    show: (args) =>
      args.at(-1) === 'aaaaaaaa' ? envelope({ id: 'aaaaaaaa' }) : failure('no record'),
  });
  const byTestId = await renderWithMesa(
    <App />,
    bridge,
    fakePlatform({
      deepLinks: {
        current: async () => null,
        onOpen: async (handler) => {
          opened = handler;
          return () => {};
        },
      },
    }),
  );
  await act(async () => opened(['mesa://session/%61aaaaaaa']));
  expect(selected()).toContain('aaaaaaaa');
  expect(lookups(calls)).toEqual([['--json', 'show', '--full', '--', 'aaaaaaaa']]);
  await act(async () => opened(['mesa://session/bbbbbbbb']));
  expect(guidance()).toContain('bbbbbbbb is unavailable');
  expect(selected()).toContain('aaaaaaaa');
  const count = lookups(calls).length;
  for (const link of [
    'mesa://session/%zz',
    'mesa://session/aaaaaaaa?profile=',
    'mesa://session/aaaaaaaa?profile=%ff',
    'mesa://session/aaaaaaaa?profile=a&profile=b',
    'mesa://session/../aaaaaaaa',
    'mesa://unknown/aaaaaaaa',
  ]) {
    await act(async () => opened([link]));
    expect(guidance()).toContain('Invalid Mesa link');
    expect(lookups(calls)).toHaveLength(count);
    expect(byTestId('projects-screen')).toHaveLength(0);
  }
  expect(toastTexts(byTestId)).toEqual([]);
  const clone = 'mesa://clone?url=https%3A%2F%2Fexample.com%2Fteam%2Flantern-cove.git';
  await act(async () => opened([clone]));
  expect(byTestId('projects-screen')).toHaveLength(0);
  expect(byTestId('clone-project-dialog')).toHaveLength(1);
  expect((byTestId('repository-url')[0] as HTMLInputElement).value).toBe(clone);
  expect(calls.some((args) => args[1] === 'projects' && args[2] === 'clone')).toBe(false);
  expect(guidance()).toBeUndefined();
});

test.each([true, false])(
  'profile replacement clears selection and ignores a prior profile pending %s lookup',
  async (success) => {
    let opened: (urls: string[]) => void = () => {};
    const pending = deferred();
    let firstShows = 0;
    const first = fakeBridge({
      show: () => (++firstShows === 1 ? envelope({ id: 'aaaaaaaa' }) : pending.promise),
    });
    const second = fakeBridge({
      profile: () => envelope({ profile: 'second', dir: '/h/second' }),
      show: () => envelope({ id: 'bbbbbbbb' }),
    });
    const platform = fakePlatform({
      deepLinks: {
        current: async () => null,
        onOpen: async (handler) => {
          opened = handler;
          return () => {};
        },
      },
    });
    let use: (bridge: Bridge) => void = () => {};
    function Profiles() {
      const [bridge, setBridge] = useState<Bridge>(() => first.bridge);
      use = (next) => setBridge(() => next);
      return (
        <MesaRoot bridge={bridge} platform={platform}>
          <App />
        </MesaRoot>
      );
    }
    const byTestId = await renderWithMesa(<Profiles />, first.bridge);
    await act(async () => opened([sessionUri('aaaaaaaa', 'default')]));
    expect(selected()).toContain('aaaaaaaa');
    await act(async () => opened([sessionUri('bbbbbbbb', 'default')]));
    await act(async () => use(second.bridge));
    expect(selected()).toBeUndefined();
    await act(async () =>
      pending.resolve(success ? envelope({ id: 'bbbbbbbb' }) : failure('old profile failed')),
    );
    expect(selected()).toBeUndefined();
    expect(guidance()).toBeUndefined();
    expect(lookups(second.calls)).toEqual([]);
    await act(async () => opened([sessionUri('bbbbbbbb', 'default')]));
    expect(lookups(second.calls)).toEqual([]);
    expect(guidance()).toContain('profile default');
    await act(async () => opened([sessionUri('bbbbbbbb', 'second')]));
    expect(selected()).toContain('bbbbbbbb');
    expect(toastTexts(byTestId)).toEqual([]);
  },
);

test('a request link prefills Studio only after review and waits for explicit preview', async () => {
  const template = {
    info: { name: 'API templates' },
    item: [{ name: 'GET request 1', request: { method: 'GET', url: '{{baseUrl}}/shops' } }],
  };
  const { bridge, calls } = fakeBridge({
    'share read': () => envelope({ version: 3, kind: 'apiRequest', template }),
    'api list': () => envelope({ revision: 0, workspaces: [] }),
  });
  const byTestId = await renderWithMesa(
    <App />,
    bridge,
    fakePlatform({
      deepLinks: {
        current: async () => [`mesa://share/${'s'.repeat(22)}#${'K'.repeat(43)}`],
        onOpen: async () => () => {},
      },
    }),
  );
  expect(byTestId('api-import')).toHaveLength(0);
  expect(byTestId('shared-request-dialog')[0]?.closest('.studio-layer')).toBeNull();
  await click(byTestId('shared-request-review')[0]);
  await attached();
  expect(byTestId('shared-request-dialog')).toHaveLength(0);
  const text = document.querySelector<HTMLTextAreaElement>('[aria-label="API definition"]');
  expect(JSON.parse(text?.value ?? '')).toEqual(template);
  expect(byTestId('api-import')[0]?.closest('.studio-layer')).toBeTruthy();
  expect(byTestId('api-import-submit')[0]?.textContent).toBe('Preview import');
  // Studio reads what it keeps. Nothing is previewed, saved or sent yet.
  expect(calls.filter((args) => args[1] === 'api').map((args) => args[2])).toEqual([
    'list',
    'secrets',
  ]);
  expect(calls.some((args) => args[1] === 'open')).toBe(false);
});

test('a share link shows the share and starts nothing, and no later link replaces it', async () => {
  let opened: (urls: string[]) => void = () => {};
  const { bridge, calls } = fakeBridge({
    'share read': () =>
      envelope({
        title: 'Light the cove',
        project: 'lantern-cove',
        agent: 'claude',
        model: null,
        turns: 4,
        older: false,
        files: [],
        patch: false,
        repository: null,
        matches: [],
        misfits: [],
        unfit: null,
      }),
  });
  const byTestId = await renderWithMesa(
    <App />,
    bridge,
    fakePlatform({
      deepLinks: {
        current: async () => null,
        onOpen: async (handler) => {
          opened = handler;
          return () => {};
        },
      },
    }),
  );
  const link = (letter: string) => `mesa://share/${letter.repeat(22)}#${'A'.repeat(43)}`;
  const reads = () => calls.filter((args) => args[1] === 'share');
  for (const bad of [`${link('a')}&yes=1`, link('a').replace('#', '?store=evil.example#')]) {
    await act(async () => opened([bad]));
    expect(guidance()).toContain('Invalid Mesa link');
    expect(guidance()).not.toContain('AAAA');
  }
  expect(reads()).toEqual([]);
  await act(async () => opened([link('a'), link('b')]));
  expect(guidance()).toBeUndefined();
  // The link has the share's key: the dialog shows what it opened, not the link.
  expect(byTestId('shared-session-dialog')[0]?.textContent).toContain('Light the cove');
  expect(byTestId('shared-link')).toHaveLength(0);
  expect(reads()).toEqual([['--json', 'share', 'read', '--summary', '--', '-']]);
  expect(calls.some((args) => args[1] === 'open')).toBe(false);
  await act(async () => opened([link('c')]));
  expect(reads()).toHaveLength(1);
  expect(toastTexts(byTestId).at(-1)).toContain('Close the share that is open');
});

test('a library invitation says whose it is and joins nothing, and no later link replaces it', async () => {
  let opened: (urls: string[]) => void = () => {};
  const { bridge, calls } = fakeBridge({
    'library join': () =>
      envelope({
        joined: false,
        name: 'Lantern Cove',
        repository: 'github.com/lantern-cove/library',
        way: 'pull-requests',
        owner: null,
        skills: [],
        means: 'Whoever may merge there sends instructions to the agents on this Mac.',
        from: 'cy',
      }),
  });
  const byTestId = await renderWithMesa(
    <App />,
    bridge,
    fakePlatform({
      deepLinks: {
        current: async () => [],
        onOpen: async (listener) => {
          opened = listener;
          return () => {};
        },
      },
    }),
  );
  await act(async () => opened(['mesa://library#first']));
  await act(async () => opened(['mesa://library#second']));
  await act(async () => opened(['mesa://library/other#third']));
  expect(byTestId('library-join')[0]?.textContent).toContain('Join Lantern Cove?');
  expect(calls.filter((args) => args[1] === 'library' && args[2] === 'join')).toEqual([
    ['--json', 'library', 'join', '--', 'mesa://library#first'],
  ]);
  expect(toastTexts(byTestId).at(-1)).toContain('Close the invitation that is open');
});

test('a file link opens the file at its line on its project page, and not from another profile', async () => {
  let opened: (urls: string[]) => void = () => {};
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    profile: () => envelope({ profile: 'coast', dir: '/h/coast' }),
    'files read': () =>
      envelope({ path: 'docs/a.md', text: 'one\ntwo\n', revision: 'a'.repeat(64), lines: 2 }),
  });
  await renderWithMesa(
    <App />,
    bridge,
    fakePlatform({
      deepLinks: {
        current: async () => null,
        onOpen: async (listener) => {
          opened = listener;
          return () => {};
        },
      },
    }),
  );
  const link =
    'mesa://file/lantern-cove/docs%2Fa.md?checkout=%2Fsrc%2Flantern-cove&line=2&profile=';
  const reads = () => calls.filter((args) => args[1] === 'files' && args[2] === 'read');
  await act(async () => opened([`${link}other`]));
  expect(guidance()).toContain('This file link belongs to profile other');
  expect(reads()).toEqual([]);
  await act(async () => opened([`${link}coast`]));
  expect((await shownEditor()).line()).toBe(2);
  // The project's own folder needs no name.
  expect(reads()[0]).toEqual(['--json', 'files', 'read', '--', 'lantern-cove', 'docs/a.md']);
});

test('a link to a bot, a group or an item opens its screen and starts nothing; one to what is gone says so', async () => {
  const scout = testBot('scout');
  let opened: (urls: string[]) => void = () => {};
  const { bridge, calls } = fakeBridge({
    'bots list': () => envelope([scout]),
    'bots show': () => envelope(testBotDetail(scout, { home: 'aaaaaaaa' })),
    'bots groups': () => envelope({ groups: [] }),
    'bots items show': () => failure('no item dddddddd', 'not_found'),
  });
  await renderWithMesa(
    <App />,
    bridge,
    fakePlatform({
      deepLinks: {
        current: async () => null,
        onOpen: async (handler) => {
          opened = handler;
          return () => {};
        },
      },
    }),
  );
  const open = (link: string) => act(async () => opened([link]));
  await open(botUri({ kind: 'bot', id: scout.id }, 'default'));
  expect(selected()).toContain('aaaaaaaa');
  expect(guidance()).toBeUndefined();
  await open('mesa://bot/gone');
  expect(guidance()).toContain('This bot is gone');
  await open('mesa://bot-group/g1');
  expect(guidance()).toContain('This group is gone');
  await open('mesa://bot-item/dddddddd');
  expect(guidance()).toContain('This item is gone');
  await open(botUri({ kind: 'bot', id: scout.id }, 'second'));
  expect(guidance()).toContain('belongs to profile second');
  await open('mesa://bot/b1?text=Hello');
  expect(guidance()).toContain('Invalid Mesa link');
  const said = calls.map((args) => args.slice(1, 3).join(' '));
  for (const acts of ['bots chat', 'bots ask', 'bots set', 'wake'])
    expect(said).not.toContain(acts);
});
