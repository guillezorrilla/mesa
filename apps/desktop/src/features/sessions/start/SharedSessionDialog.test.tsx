// @vitest-environment happy-dom
import type { SharedSummary } from '@mesa/core';
import { expect, test } from 'vitest';
import {
  choose,
  click,
  envelope,
  failure,
  fakeBridge,
  fill,
  PROJECTS,
  renderWithMesa,
} from '@/lib/testing';
import { SharedSessionDialog } from './SharedSessionDialog';

const KEY = 'K'.repeat(43);
const LINK = `https://mesa-hq.pages.dev/s/${'s'.repeat(22)}#${KEY}`;
const [lantern] = PROJECTS.filter((project) => project.exists);
if (!lantern) throw new Error('no project to start on');
const FIRST = lantern.name;
const SECOND = 'tide-pool';
const projects = [lantern, { ...lantern, name: SECOND, label: SECOND }];

const shared = (over: Partial<SharedSummary> = {}): SharedSummary => ({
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
  ...over,
});

async function dialog(
  options: {
    link?: string;
    read?: unknown | ((args: string[]) => unknown);
    open?: () => unknown;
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
    open: (_, stdin) => {
      stdins.push(stdin);
      return options.open?.() ?? envelope({ id: 'aaaaaaaa', receipt: null });
    },
  });
  const byTestId = await renderWithMesa(
    <SharedSessionDialog
      link={options.link ?? ''}
      projects={projects}
      onOpened={(id) => opened.push(id)}
      onCancel={() => {}}
    />,
    bridge,
  );
  const start = () => byTestId('shared-session-start')[0] as HTMLButtonElement;
  const opens = () => calls.filter((args) => args[1] === 'open');
  return { byTestId, calls, stdins, opened, start, opens };
}

test('a pasted link shows the share, and Start session starts from it with the link on stdin', async () => {
  const { byTestId, calls, stdins, opened, start, opens } = await dialog();
  expect(start().disabled).toBe(true);
  await fill('shared-link', 'https://evil.example/s/x#y');
  expect(byTestId('shared-link-error')).toHaveLength(1);
  expect(calls).toEqual([]);
  await fill('shared-link', ` ${LINK} `);
  const text = byTestId('shared-summary')[0]?.textContent;
  for (const said of [
    'Light the cove',
    FIRST,
    '4, older ones not shared',
    '2 files changed',
    'lamp.rs+3 -1',
    'lamp.pngnot in the share',
  ])
    expect(text).toContain(said);
  expect(opens()).toEqual([]);
  await fill('shared-goal', 'Finish the lamp');
  await click(byTestId('shared-apply-diff')[0]);
  await click(start());
  expect(opens()).toEqual([
    [
      '--json',
      'open',
      '--no-parent',
      '--from-share=-',
      '--goal=Finish the lamp',
      '--apply-diff',
      '--',
      FIRST,
    ],
  ]);
  expect(opened).toEqual(['aaaaaaaa']);
  expect(stdins).toEqual([LINK, LINK]);
  expect(JSON.stringify(calls)).not.toContain(KEY);
});

test('a share of another project starts only once the person agreed to this one', async () => {
  const { byTestId, start, opens } = await dialog({
    link: LINK,
    read: envelope(shared({ project: 'elsewhere', patch: false })),
  });
  expect(byTestId('shared-apply-diff')).toHaveLength(0);
  expect(start().disabled).toBe(true);
  await click(byTestId('shared-other-project')[0]);
  expect(start().disabled).toBe(false);
  // Agreed for one project only.
  await choose(document.getElementById('shared-project') as HTMLSelectElement, SECOND);
  expect(start().disabled).toBe(true);
  await click(byTestId('shared-other-project')[0]);
  await click(start());
  expect(opens()).toEqual([
    ['--json', 'open', '--no-parent', '--from-share=-', '--yes', '--', SECOND],
  ]);
});

test('a share that cannot be read starts nothing, and a refused start says why', async () => {
  const gone = await dialog({ link: LINK, read: failure('this share expired or was removed') });
  expect(gone.byTestId('shared-link-error')[0]?.textContent).toContain('expired or was removed');
  expect(gone.start().disabled).toBe(true);

  const refused = await dialog({ link: LINK, open: () => failure('the diff does not apply') });
  await click(refused.start());
  expect(refused.byTestId('shared-refused')[0]?.textContent).toBe('the diff does not apply');
  expect(refused.opened).toEqual([]);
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
  expect(byTestId('shared-host')[0]?.textContent).toContain('s3.cove.example');
  expect(start().disabled).toBe(true);
  expect(calls).toHaveLength(1);
  await click(byTestId('shared-host')[0]?.querySelector('button') ?? undefined);
  expect(byTestId('shared-summary')).toHaveLength(1);
  await click(start());
  expect(opens()[0]).toContain('--from-host=s3.cove.example');
});
