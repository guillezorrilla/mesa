// @vitest-environment happy-dom
import { expect, test } from 'vitest';
import { choose, click, envelope, fakeBridge, renderWithMesa } from '@/lib/testing';
import { NavigateContext } from '@/lib/window/useNavigate';
import type { WorkspaceView } from '@/lib/window/workspaceView';
import { ReviewsScreen } from '../ReviewsScreen';
import { PrSetupScreen } from './PrSetupScreen';

// Invented accounts and a project only on this Mac.
const create = (login: string) =>
  `token="$(gh auth token --hostname github.com --user '${login}')" && GH_TOKEN="$token" gh repo create`;
const accounts = [
  { login: 'pebble', active: true, create: create('pebble') },
  { login: 'kelp-works', active: false, create: create('kelp-works') },
];
/** The pull requests of the one project. */
const Reviews = () => (
  <ReviewsScreen
    view={{ kind: 'reviews' }}
    onView={() => undefined}
    project="pos-bridge"
    onProject={() => undefined}
    sessions={[]}
  >
    {null}
  </ReviewsScreen>
);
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
    <NavigateContext value={(view) => views.push(view)}>
      <Reviews />
    </NavigateContext>,
    bridge,
  );
  expect(byTestId('put-on-github')[0]?.textContent).toContain('pos-bridge is only on this Mac.');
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
      <NavigateContext value={() => undefined}>
        <Reviews />
      </NavigateContext>,
      bridge,
    );
    expect(byTestId('put-on-github')).toHaveLength(0);
  }
});
