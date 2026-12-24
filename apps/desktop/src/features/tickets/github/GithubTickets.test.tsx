// @vitest-environment happy-dom
import type { ListedTicket } from '@mesa/core';
import { act } from 'react';
import { beforeEach, expect, test } from 'vitest';
import { TaskPanel } from '@/features/tasks/panel/TaskPanel';
import { click, envelope, fakeBridge, renderWithMesa } from '@/lib/testing';
import { FollowRepoDialog } from '../follow/github/FollowRepoDialog';

const REPO = 'harbor-co/harbor-api';
const INSTALL = 'https://github.com/apps/mesa-for-tickets/installations/new';
const harborApi = { name: 'harbor-api', describe: 'harbor-co, assigned to me' };

const TICKET: ListedTicket = {
  id: `github:${REPO}#412`,
  provider: 'github',
  key: `${REPO}#412`,
  summary: 'Tide chart shows UTC',
  status: 'Open',
  category: 'new',
  assignee: 'mira-keel',
  assignees: [{ id: '7002', name: 'mira-keel' }],
  url: `https://github.com/${REPO}/issues/412`,
  mine: false,
  scope: { id: `github:${REPO}`, name: REPO },
  sprint: null,
  epic: null,
  sessions: [],
};
const shown = (number: number) =>
  envelope({
    id: `github:${REPO}#${number}`,
    provider: 'github',
    key: `${REPO}#${number}`,
    summary: 'Tide chart shows UTC',
    status: 'Open',
    category: 'new',
    assignee: { name: 'mira-keel', accountId: '7002' },
    assignees: [{ name: 'mira-keel', accountId: '7002' }],
    labels: [
      { name: 'bug', color: 'd73a4a' },
      { name: 'frontend', color: '0e8a16' },
    ],
    milestone: 'v2.4',
    repository: REPO,
    description: 'Show times in the **harbor** zone.',
    comments: [{ author: 'ash-pier', created: '2026-09-23T10:00:00Z', markdown: 'Seen on 14.' }],
    url: `https://github.com/${REPO}/issues/${number}`,
    mine: false,
    sessions: [],
  });
const button = (label: string) =>
  [...document.querySelectorAll<HTMLElement>('button, a, [role="menuitem"]')].find(
    (item) => item.textContent?.trim() === label || item.getAttribute('aria-label') === label,
  );
const words = (calls: string[][]) => calls.map((args) => args.slice(1).join(' '));

beforeEach(() => {
  localStorage.clear();
  document.addEventListener(
    'click',
    (event) => {
      if ((event.target as Element).closest?.('a[target="_blank"]')) event.preventDefault();
    },
    true,
  );
});

test("a GitHub issue's panel shows its assignees, labels, milestone and repo, and adds the person", async () => {
  const { bridge, calls } = fakeBridge({
    'tickets show': (args) => shown(Number(String(args.at(-1)).split('#')[1])),
    'tickets assign': () => envelope({ key: `${REPO}#412`, assignee: 'Rowan Tide', receipt: null }),
  });
  const byTestId = await renderWithMesa(
    <TaskPanel
      open
      ticket={TICKET}
      room={0}
      projects={[]}
      onChanged={() => {}}
      onSession={() => {}}
      onClose={() => {}}
    />,
    bridge,
  );
  const panel = byTestId('task-panel')[0];
  expect(words(calls)).toContain(`tickets show -- github:${REPO}#412`);
  // The tracker icon sits by the id; then GitHub's own rows.
  expect(panel?.querySelector('svg + .font-mono')?.textContent).toBe('#412');
  expect(panel?.textContent).toContain(`LabelsbugfrontendMilestonev2.4Repository${REPO}`);
  expect(panel?.textContent).toContain('MKmira-keelAssign to me');
  expect(panel?.textContent).toContain('Show times in the harbor zone.');
  expect(panel?.textContent).toContain('Seen on 14.');
  await click(button('Assign to me'));
  expect(words(calls)).toContain(`tickets assign -- github:${REPO}#412`);
});

test('a GitHub view picks a repo, narrows by label and milestone with a live count, and gives Mesa access to a new repo', async () => {
  let repos = [REPO, 'harbor-co/tide-feed'];
  const { bridge, calls } = fakeBridge({
    'tickets views': () =>
      envelope([{ ...harborApi, provider: 'github', repo: REPO, following: ['lantern-cove'] }]),
    'tickets repos': () =>
      envelope({
        repos: repos.map((fullName) => ({
          fullName,
          private: true,
          url: '',
          origin: false,
        })),
        install: INSTALL,
      }),
    'tickets repo': () =>
      envelope({
        repo: REPO,
        labels: [
          { name: 'bug', color: 'd73a4a' },
          { name: 'docs', color: 'cccccc' },
        ],
        milestones: [{ number: 3, title: 'v2.4' }],
      }),
    'tickets preview': () =>
      envelope({
        describe: 'x',
        jql: `GET /repos/${REPO}/issues?state=open&assignee=rowan-tide&labels=bug&milestone=3`,
        count: 2,
        more: false,
      }),
    'tickets views add': () => envelope({ name: 'berth-planner', describe: 'x' }),
  });
  const byTestId = await renderWithMesa(
    <FollowRepoDialog onFollowed={() => {}} onCancel={() => {}} />,
    bridge,
  );
  const dialog = () => byTestId('follow-view-dialog')[0]?.textContent ?? '';
  expect(dialog()).toContain(
    'New GitHub viewSaved for Tasks. Manage views says which projects follow it',
  );
  expect(byTestId('repo-button')[0]?.textContent).toBe(REPO);
  // The filters start empty: Any label, Any milestone, each picked from a searchable list.
  const item = (name: string) =>
    [...document.querySelectorAll<HTMLElement>('[cmdk-item]')].find((i) => i.textContent === name);
  expect(byTestId('labels-button')[0]?.textContent).toBe('Any label');
  expect(byTestId('milestone-button')[0]?.textContent).toBe('Any milestone');
  await click(byTestId('labels-button')[0]);
  expect(document.querySelector('[cmdk-input]')?.getAttribute('placeholder')).toBe(
    'Search 2 labels',
  );
  await click(item('bug'));
  // Several labels can be ticked in a row: the list stays open, the picked one checked.
  expect(item('bug')?.getAttribute('aria-checked')).toBe('true');
  expect(
    byTestId('repo-filters')[0]?.querySelector('[aria-label="Remove label bug"]'),
  ).toBeTruthy();
  await click(item('docs'));
  expect(dialog()).toContain('Issues must have every label picked.');
  await click(button('Remove label docs'));
  expect(byTestId('labels-button')[0]?.textContent).toBe('Add label');
  await click(byTestId('milestone-button')[0]);
  await click(item('v2.4'));
  expect(byTestId('milestone-button')[0]?.textContent).toBe('v2.4');
  // One milestone: picking it closes the list.
  expect(item('Any milestone')).toBeUndefined();
  expect(words(calls)).toContain(
    `tickets preview --provider github --repo ${REPO} --label=bug --milestone 3 --everyone`,
  );
  expect(dialog()).toContain(
    '2 issues right now, pull requests left out, shown as "harbor-api 2".',
  );
  expect(dialog()).toContain('Advanced: the request Mesa sends');
  expect(dialog()).toContain('Only issues assigned to me');
  expect(dialog()).toContain('Hide closed issues');

  // A repo made after connecting: Give Mesa access on GitHub, then back in the window it is picked.
  expect(dialog()).toContain('Mesa can read 2 of your repos.');
  const give = button('Made a new repo? Give Mesa access on GitHub') as HTMLAnchorElement;
  expect(give.getAttribute('href')).toBe(INSTALL);
  await click(give);
  expect(dialog()).toContain(
    'Finish on GitHub: tick the repos Mesa may read, then come back here.',
  );
  repos = [...repos, 'harbor-co/berth-planner'];
  await act(async () => {
    window.dispatchEvent(new Event('focus'));
  });
  expect(dialog()).toContain("Mesa can now read harbor-co/berth-planner; it's picked above.");
  expect(byTestId('repo-button')[0]?.textContent).toBe('harbor-co/berth-plannerJust added');
  await click(byTestId('confirm-follow-view')[0]);
  expect(words(calls)).toContain(
    'tickets views add --provider github --repo harbor-co/berth-planner --everyone -- berth-planner',
  );
});
