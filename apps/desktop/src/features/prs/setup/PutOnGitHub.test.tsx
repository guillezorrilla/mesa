// @vitest-environment happy-dom
import { expect, test } from 'vitest';
import { choose, click, envelope, fakeBridge, renderWithMesa } from '@/lib/testing';
import { NavigateContext } from '@/lib/window/useNavigate';
import type { WorkspaceView } from '@/lib/window/workspaceView';
import { ProjectReviews } from '../list/ProjectReviews';
import { PrSetupScreen } from './PrSetupScreen';

// Invented accounts and a project only on this Mac.
const create = (login: string) =>
  `token="$(gh auth token --hostname github.com --user '${login}')" && GH_TOKEN="$token" gh repo create`;
const accounts = [
  { login: 'pebble', active: true, create: create('pebble') },
  { login: 'kelp-works', active: false, create: create('kelp-works') },
];
const button = (name: string) =>
  [...document.querySelectorAll<HTMLElement>('button')].find((b) => b.textContent === name);

test('Put it on GitHub runs as the account picked, the active one first, never switching gh', async () => {
  const { bridge, calls } = fakeBridge({
    'prs setup': () => envelope([{ project: 'pos-bridge', accounts }]),
    open: () => envelope({ id: 'termterm', receipt: null }),
  });
  await renderWithMesa(<PrSetupScreen project="pos-bridge" onSession={() => undefined} />, bridge);
  expect(document.body.textContent).toContain('The repository is created under pebble.');
  await choose(document.querySelector<HTMLElement>('#github-account') ?? undefined, 'kelp-works');
  expect(document.body.textContent).toContain('The repository is created under kelp-works.');
  await click(button('Put it on GitHub'));
  const run = calls.flat().find((arg) => arg.startsWith('--run='));
  expect(run).toBe(`--run=${create('kelp-works')}`);
});

test('a project with no origin is offered GitHub in its reviews, opening its setup', async () => {
  const views: WorkspaceView[] = [];
  const { bridge } = fakeBridge({
    'prs setup': () => envelope([{ project: 'pos-bridge', provider: null }]),
    prs: () => envelope({ prs: [], blocked: [], problems: [], quiet: [] }),
  });
  const byTestId = await renderWithMesa(
    <NavigateContext.Provider value={(view) => views.push(view)}>
      <ProjectReviews project="pos-bridge" onSetup={() => undefined} onOpen={() => undefined} />
    </NavigateContext.Provider>,
    bridge,
  );
  expect(byTestId('put-on-github')[0]?.textContent).toContain(
    'Put pos-bridge on GitHub or Bitbucket',
  );
  await click(button('Put it on GitHub'));
  expect(views).toEqual([{ kind: 'prs-setup', project: 'pos-bridge' }]);
});

test('a project with an origin, or one elsewhere, is offered nothing', async () => {
  for (const row of [
    { project: 'pos-bridge', provider: 'github', state: 'ready' },
    { project: 'pos-bridge', provider: null, elsewhere: true },
  ]) {
    const { bridge } = fakeBridge({
      'prs setup': () => envelope([row]),
      prs: () => envelope({ prs: [], blocked: [], problems: [], quiet: [] }),
    });
    const byTestId = await renderWithMesa(
      <NavigateContext.Provider value={() => undefined}>
        <ProjectReviews project="pos-bridge" onSetup={() => undefined} onOpen={() => undefined} />
      </NavigateContext.Provider>,
      bridge,
    );
    expect(byTestId('put-on-github')).toHaveLength(0);
  }
});
