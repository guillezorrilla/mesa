// @vitest-environment happy-dom
import type { PrSetupRow } from '@mesa/core';
import { expect, test } from 'vitest';
import {
  button,
  click,
  envelope,
  fakeBridge,
  fakePlatform,
  prRow,
  renderWithMesa,
} from '@/lib/testing';
import { PrSetupScreen } from './PrSetupScreen';

// An invented project on Bitbucket, without twg.
const blocked: PrSetupRow = {
  project: 'pos-bridge',
  provider: 'bitbucket',
  cli: 'twg',
  state: 'missing',
  next: 'brew install atlassian/twg/twg',
};

test('setup walks Install, Sign in, Connect Bitbucket and Check, resuming from what is done', async () => {
  let state: PrSetupRow['state'] = 'missing';
  const opened: string[] = [];
  const platform = fakePlatform();
  const { bridge, calls } = fakeBridge({
    'prs setup': () => envelope([{ ...blocked, state }]),
    'doctor install': () => {
      state = 'unauthenticated';
      return envelope({ name: 'twg', installed: true });
    },
    open: () => envelope({ id: 'termterm', receipt: null }),
    prs: () =>
      envelope({
        prs: [prRow({ project: 'pos-bridge', number: 7 })],
        blocked: [],
        problems: [],
        quiet: [],
      }),
  });
  const byTestId = await renderWithMesa(
    <PrSetupScreen project="pos-bridge" onSession={(id) => opened.push(id)} />,
    bridge,
    platform,
  );
  const states = () =>
    [...(byTestId('pr-setup')[0]?.querySelectorAll('li') ?? [])].map((step) =>
      step.textContent?.includes(', done')
        ? 'done'
        : step.querySelector('button')
          ? 'current'
          : 'later',
    );
  expect(document.body.textContent).toContain('Connect Bitbucket');
  expect(states()).toEqual(['current', 'later', 'later', 'later']);

  await click(button('Install'));
  expect(calls.some((c) => c.join(' ') === '--json doctor install twg')).toBe(true);
  expect(states()).toEqual(['done', 'current', 'later', 'later']);

  await click(button('Open terminal'));
  expect(
    calls.some(
      (c) => c.includes('--terminal') && c.includes('--run=twg login') && c.at(-1) === 'pos-bridge',
    ),
  ).toBe(true);
  expect(platform.pasteboard).toEqual([]);
  expect(opened).toEqual(['termterm']);

  state = 'ready';
  await click(button('Check'));
  expect(states()).toEqual(['done', 'done', 'current', 'later']);

  await click(button('Open terminal'));
  expect(calls.some((c) => c.includes('--run=twg setup bitbucket'))).toBe(true);
  expect(states()).toEqual(['done', 'done', 'done', 'current']);
  expect(localStorage.length).toBe(0);

  const setupReads = calls.filter((c) => c[1] === 'prs' && c[2] === 'setup').length;
  await click(button('Check'));
  expect(states()).toEqual(['done', 'done', 'done', 'done']);
  // The proof is listing the project; setup is not read again for it.
  expect(calls.at(-1)).toEqual(['--json', 'prs', '--project', 'pos-bridge']);
  expect(calls.filter((c) => c[1] === 'prs' && c[2] === 'setup')).toHaveLength(setupReads);
  expect(document.body.textContent).toContain('Bitbucket is connected.');
});

test('without Homebrew, Install shows the official installer to copy, then Check again leads', async () => {
  const { bridge, calls } = fakeBridge({
    'prs setup': () => envelope([blocked]),
    'doctor install': () => ({
      ok: false,
      error: { code: 'not_found', message: 'Homebrew is not installed' },
    }),
  });
  await renderWithMesa(<PrSetupScreen project="pos-bridge" onSession={() => undefined} />, bridge);
  await click(button('Install'));
  expect(document.body.textContent).toContain(
    'bash <(curl -fsSL https://teamwork-graph.atlassian.com/cli/install)',
  );
  // Install would only fail again: it gives way to Check again, which reads the setup.
  expect(button('Install')).toBeUndefined();
  const reads = calls.filter((c) => c[1] === 'prs' && c[2] === 'setup').length;
  await click(button('Check again'));
  expect(calls.filter((c) => c[1] === 'prs' && c[2] === 'setup').length).toBeGreaterThan(reads);
});

test('a project that is not on GitHub or Bitbucket gets a way to put it there', async () => {
  const opened: string[] = [];
  const { bridge, calls } = fakeBridge({
    'prs setup': () =>
      envelope([{ project: 'pos-bridge', create: 'gh auth login --web && gh repo create' }]),
    open: () => envelope({ id: 'termterm', receipt: null }),
  });
  await renderWithMesa(
    <PrSetupScreen project="pos-bridge" onSession={(id) => opened.push(id)} />,
    bridge,
  );
  await click(button('Put it on GitHub'));
  expect(calls.some((c) => c.some((arg) => /^--run=.*&& gh repo create$/.test(arg)))).toBe(true);
  expect(opened).toEqual(['termterm']);
});

test('a project whose origin is on another host is not offered GitHub', async () => {
  const { bridge } = fakeBridge({
    'prs setup': () => envelope([{ project: 'pos-bridge', elsewhere: true }]),
  });
  const byTestId = await renderWithMesa(
    <PrSetupScreen project="pos-bridge" onSession={() => undefined} />,
    bridge,
  );
  expect(byTestId('pr-setup-elsewhere')).toHaveLength(1);
  expect(button('Put it on GitHub')).toBeUndefined();
});
