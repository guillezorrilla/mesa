// @vitest-environment happy-dom
import type { SharedSessionSummary } from '@mesa/core';
import { expect, test } from 'vitest';
import {
  click,
  envelope,
  failure,
  fakeBridge,
  fakePlatform,
  fill,
  PROJECTS,
  pick,
  renderWithMesa,
} from '@/lib/testing';
import { SharedSessionDialog } from './SharedSessionDialog';

const KEY = 'K'.repeat(43);
const LINK = `https://mesaai.dev/s/${'s'.repeat(22)}#${KEY}`;
const [lantern] = PROJECTS.filter((project) => project.exists);
if (!lantern) throw new Error('no project to start on');
const FIRST = lantern.name;
const SECOND = 'tide-pool';
const projects = [lantern, { ...lantern, name: SECOND, label: SECOND }];

const shared = (over: Partial<SharedSessionSummary> = {}): SharedSessionSummary => ({
  title: 'Light the cove',
  project: FIRST,
  agent: 'claude',
  model: null,
  turns: 4,
  older: true,
  files: [
    { path: 'lamp.rs', added: 3, removed: 1, leftOut: false },
    { path: 'lamp.png', added: 0, removed: 0, leftOut: true },
  ],
  patch: true,
  repository: 'git.example.com/tide/cove',
  matches: [FIRST],
  misfits: [],
  unfit: null,
  ...over,
});

async function dialog(
  options: {
    link?: string;
    read?: unknown | ((args: string[]) => unknown);
    open?: () => unknown;
    onCloned?: () => void;
    onReview?: (json: string) => void;
  } = {},
) {
  const stdins: (string | undefined)[] = [];
  const opened: string[] = [];
  const { bridge, calls } = fakeBridge({
    'share read': (args, stdin) => {
      stdins.push(stdin);
      if (typeof options.read === 'function') return options.read(args);
      return options.read ?? envelope(shared());
    },
    'projects clone': () => envelope({ name: SECOND, receipt: null }),
    'hooks install': () => envelope({ codex: { changed: false }, receipt: null }),
    open: (_, stdin) => {
      stdins.push(stdin);
      return options.open?.() ?? envelope({ id: 'aaaaaaaa', receipt: null });
    },
  });
  const platform = fakePlatform();
  const byTestId = await renderWithMesa(
    <SharedSessionDialog
      link={options.link ?? ''}
      projects={projects}
      onCloned={async () => options.onCloned?.()}
      onReview={options.onReview}
      onOpened={(id) => opened.push(id)}
      onCancel={() => {}}
    />,
    bridge,
    platform,
  );
  const start = () => byTestId('shared-session-start')[0] as HTMLButtonElement;
  const opens = () => calls.filter((args) => args[1] === 'open');
  return { byTestId, calls, stdins, opened, start, opens, pasteboard: platform.pasteboard };
}

const text = (nodes: HTMLElement[]) => nodes[0]?.textContent ?? '';
const label = (button: HTMLButtonElement) => button.textContent;

test('a request link reviews and copies only the template without a session or send', async () => {
  const template = {
    info: { name: 'API templates' },
    item: [{ name: 'GET request 1', request: { method: 'GET', url: '{{baseUrl}}/{{route1}}' } }],
  };
  const reviewed: string[] = [];
  const { byTestId, calls, opened, pasteboard } = await dialog({
    link: LINK,
    onReview: (json) => reviewed.push(json),
    read: envelope({ version: 3, kind: 'apiRequest', template }),
  });
  const review = text(byTestId('shared-request-dialog'));
  expect(review).toContain('Paste text');
  expect(review).toContain('{{baseUrl}}/{{route1}}');
  expect(review).not.toContain(KEY);
  expect(byTestId('shared-session-start')).toHaveLength(0);
  expect(pasteboard).toEqual([]);
  await click(byTestId('shared-request-copy')[0]);
  expect(JSON.parse(pasteboard[0] ?? '')).toEqual(template);
  expect(reviewed).toEqual([]);
  await click(byTestId('shared-request-review')[0]);
  expect(JSON.parse(reviewed[0] ?? '')).toEqual(template);
  expect(opened).toEqual([]);
  expect(calls.map((args) => args.slice(1, 3))).toEqual([['share', 'read']]);
});

test('a pasted link shows what the share is, then opens with it as context and nothing sent', async () => {
  const { byTestId, calls, stdins, opened, start, opens } = await dialog();
  expect(byTestId('shared-link-open')[0]?.hasAttribute('disabled')).toBe(true);
  await fill('shared-link', ` ${LINK} `);
  expect(calls).toEqual([]);
  await click(byTestId('shared-link-open')[0]);
  // The link is not shown once it is read, and there is no goal to write.
  expect(byTestId('shared-link')).toHaveLength(0);
  const said = document.body.textContent;
  for (const words of [
    'Light the cove',
    'Another person shared this session with you.',
    '4 turns, older ones not shared',
    '2 files changed',
    'lamp.rs+3 -1',
    'lamp.pngnot in the share',
    `Continue in ${FIRST}`,
    'Nothing is sent: you type first.',
  ])
    expect(said).toContain(words);
  expect(document.querySelector('textarea')).toBeNull();
  expect(said).not.toContain(KEY);
  await click(byTestId('shared-apply-diff')[0]);
  await click(start());
  expect(opens()).toEqual([
    ['--json', 'open', '--no-parent', '--from-share=-', '--apply-diff', '--', FIRST],
  ]);
  expect(opened).toEqual(['aaaaaaaa']);
  expect(stdins).toEqual([LINK, LINK]);
  expect(JSON.stringify(calls)).not.toContain(KEY);
});

test('changes go only into the shared project, whichever other one the person changes to', async () => {
  const { byTestId, start, opens } = await dialog({ link: LINK });
  await click(byTestId('shared-apply-diff')[0]);
  await click(byTestId('shared-change')[0]);
  await pick(document.getElementById('shared-project'), SECOND);
  expect(text(byTestId('shared-holds'))).toContain(`They go only into ${FIRST}`);
  expect(text(byTestId('shared-holds'))).toContain('cannot open, run or change them');
  expect(byTestId('shared-apply-diff')[0]?.hasAttribute('disabled')).toBe(true);
  await click(start());
  expect(opens()).toEqual([
    ['--json', 'open', '--no-parent', '--from-share=-', '--yes', '--', SECOND],
  ]);
});

test('without the project nothing is chosen but getting it, which is confirmed and comes back', async () => {
  let refreshed = 0;
  let has = false;
  const { byTestId, calls, start, opens } = await dialog({
    link: LINK,
    read: () => envelope(shared(has ? { matches: [SECOND] } : { project: 'cove', matches: [] })),
    onCloned: () => {
      refreshed += 1;
      has = true;
    },
  });
  expect(text(byTestId('shared-no-project'))).toContain('cove is not on this Mac');
  expect(text(byTestId('shared-no-project'))).toContain('open, run or change the 2 files');
  expect(text(byTestId('shared-repository'))).toBe('https://git.example.com/tide/cove');
  expect(byTestId('shared-apply-diff')).toHaveLength(0);
  expect(label(start())).toBe('Get the project');
  await click(start());
  expect(calls.filter((args) => args.includes('clone'))).toEqual([]);
  expect((byTestId('repository-url')[0] as HTMLInputElement).value).toBe(
    'https://git.example.com/tide/cove',
  );
  await click(byTestId('clone-project')[0]);
  expect(calls.filter((args) => args.includes('clone'))).toHaveLength(1);
  expect(refreshed).toBe(1);
  expect(text(byTestId('shared-holds'))).toContain(`Continue in ${SECOND}`);
  expect(opens()).toEqual([]);
});

test('without the project the person can go on in General, or in one they pick', async () => {
  const nowhere = () => dialog({ link: LINK, read: envelope(shared({ matches: [] })) });
  const general = await nowhere();
  await click(general.byTestId('shared-way-none')[0]);
  await click(general.start());
  expect(general.opens()).toEqual([
    ['--json', 'open', '--no-parent', '--from-share=-', '--yes', '--general'],
  ]);
  const other = await nowhere();
  await click(other.byTestId('shared-way-other').at(-1));
  expect(other.start().disabled).toBe(true);
});

test('a share that names no repository offers none to get', async () => {
  const { byTestId, start } = await dialog({
    link: LINK,
    read: envelope(shared({ matches: [], repository: null })),
  });
  expect(byTestId('shared-way-get')).toHaveLength(0);
  expect(label(start())).toBe('Continue');
});

test('changes that do not fit name the files, and the session starts without them', async () => {
  const { byTestId, start, opens } = await dialog({
    link: LINK,
    read: envelope(shared({ misfits: ['lamp.rs'] })),
  });
  const holds = text(byTestId('shared-holds'));
  expect(holds).toContain('lamp.rschanged here');
  expect(holds).toContain(`1 file is different in your ${FIRST}`);
  expect(byTestId('shared-apply-diff')[0]?.hasAttribute('disabled')).toBe(true);
  await click(start());
  expect(opens()).toEqual([['--json', 'open', '--no-parent', '--from-share=-', '--', FIRST]]);
});

test('a start that refuses the changes says why, and the next goes without them', async () => {
  const { byTestId, start, opens, opened } = await dialog({
    link: LINK,
    open: () => failure('the diff does not apply'),
  });
  await click(byTestId('shared-apply-diff')[0]);
  await click(start());
  expect(text(byTestId('shared-refused'))).toBe('the diff does not apply');
  expect(opened).toEqual([]);
  await click(start());
  expect(opens()[1]).not.toContain('--apply-diff');
});

test('missing hooks are said without a command, and a button installs them', async () => {
  const { byTestId, calls, start } = await dialog({
    link: LINK,
    open: () =>
      failure('Run mesa hooks install, or pass --goal', 'agent_unavailable', {
        reason: 'hooks_install',
      }),
  });
  await click(start());
  expect(text(byTestId('shared-refused'))).toBe(
    "The agent would not know that this session is shared. Install Mesa's hooks first.",
  );
  await click(byTestId('shared-install-hooks')[0]);
  expect(calls.at(-1)).toEqual(['--json', 'hooks', 'install']);
  expect(byTestId('shared-refused')).toEqual([]);
});

test('a link that opens nothing says why, and only a broken one asks for another', async () => {
  const gone = await dialog({
    link: LINK,
    read: failure('not at the store', 'not_found', { reason: 'unknown_share' }),
  });
  expect(text(gone.byTestId('shared-notice'))).toContain('This share is gone');
  expect(text(gone.byTestId('shared-notice'))).not.toContain('Paste the link');

  const company = (otherKey: boolean) =>
    failure('...', 'usage', { reason: 'company_only', company: 'Larkfield', otherKey });
  const outside = await dialog({ link: LINK, read: company(false) });
  const said = text(outside.byTestId('shared-notice').slice(-1));
  expect(said).toContain('This session is for people at Larkfield');
  expect(said).toContain('open the link on your work Mac');
  const older = await dialog({ link: LINK, read: company(true) });
  expect(text(older.byTestId('shared-notice').slice(-1))).toContain('ask your administrator');

  const offline = await dialog({ link: LINK, read: failure('cannot reach the share store') });
  expect(text(offline.byTestId('shared-notice').slice(-1))).toContain('cannot reach');
});

test('text that is no share link is asked for again, and never read', async () => {
  const { byTestId, calls } = await dialog();
  await fill('shared-link', 'https://evil.example/s/x#y');
  await click(byTestId('shared-link-open')[0]);
  expect(text(byTestId('shared-notice'))).toContain('This link does not open');
  await click(
    [...(byTestId('shared-notice')[0]?.querySelectorAll('button') ?? [])].find(
      (button) => button.textContent === 'Paste the link',
    ),
  );
  expect((byTestId('shared-link')[0] as HTMLInputElement).value).toBe('');
  expect(calls).toEqual([]);
});

test("a share in someone's own bucket is read only from the host the person agreed to", async () => {
  const link = `mesa://bucket#${KEY}.aHR0cHM`;
  const { byTestId, calls, start, opens } = await dialog({
    link,
    read: (args: string[]) =>
      args.includes('--from-host=s3.cove.example')
        ? envelope(shared())
        : failure('not in the store', 'usage', { reason: 'own_bucket', host: 's3.cove.example' }),
  });
  expect(text(byTestId('shared-host'))).toBe('s3.cove.example');
  expect(calls).toHaveLength(1);
  await click(byTestId('shared-host-agree')[0]);
  expect(byTestId('shared-holds')).toHaveLength(1);
  await click(start());
  expect(opens()[0]).toContain('--from-host=s3.cove.example');
});
