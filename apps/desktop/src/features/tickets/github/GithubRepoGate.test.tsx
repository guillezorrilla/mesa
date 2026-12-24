// @vitest-environment happy-dom
import { act } from 'react';
import { expect, test } from 'vitest';
import { click, envelope, fakeBridge, renderWithMesa } from '@/lib/testing';
import { GithubRepoGate } from './GithubRepoGate';

test("GitHub that reaches no repo sends the person to install Mesa's app, and goes on once it reaches one", async () => {
  const INSTALL = 'https://github.com/apps/mesa-for-tickets/installations/new';
  let repos: string[] = [];
  const { bridge } = fakeBridge({
    'tickets repos': () =>
      envelope({
        repos: repos.map((fullName) => ({ fullName, private: true, url: '', origin: false })),
        install: INSTALL,
      }),
  });
  await renderWithMesa(<GithubRepoGate>Reads a repo</GithubRepoGate>, bridge);
  const text = () => document.body.textContent;
  expect(text()).toContain("Signed in. Mesa can't see any repositories yet");
  const install = document.querySelector<HTMLAnchorElement>(`a[href="${INSTALL}"]`);
  // It opens the browser: only its click handler runs here.
  install?.addEventListener('click', (event) => event.preventDefault());
  await click(install ?? undefined);
  expect(text()).toContain('Finish on GitHub: pick the repos Mesa may read');
  repos = ['harbor-co/harbor-api'];
  await act(async () => {
    window.dispatchEvent(new Event('focus'));
  });
  expect(text()).toContain('Reads a repo');
});
