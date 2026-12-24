// @vitest-environment happy-dom
import { act } from 'react';
import { expect, test } from 'vitest';
import { button, click, envelope, fakeBridge, fill, renderWithMesa } from '@/lib/testing';
import { FollowViewDialog } from './FollowViewDialog';

const sprint = {
  name: 'sprint',
  describe: 'Current sprint of board Tide team (only mine, not done)',
  sprints: ['Tide 7'],
};
const atlassian = { id: 'atlassian', label: 'Atlassian', connected: true, status: 'connected' };
const words = (calls: string[][]) => calls.map((args) => args.slice(1).join(' '));

test('a Jira view picks a board, counts its tickets live, and is saved under the name typed', async () => {
  const saved: string[] = [];
  const { bridge, calls } = fakeBridge({
    'tickets views': () =>
      envelope([{ ...sprint, site: 'cloud-1', board: 42, following: ['harbor-gate'] }]),
    'tickets boards': () =>
      envelope({
        site: { id: 'cloud-1', name: 'lantern-cove' },
        boards: [
          { id: 41, name: 'Harbor team', type: 'scrum' },
          { id: 42, name: 'Tide team', type: 'scrum', project: 'LC' },
        ],
      }),
    'tickets preview': () =>
      envelope({ describe: 'x', jql: '(sprint = 7) ORDER BY Rank ASC', count: 3, more: false }),
    'sources list': () => envelope({ sources: [atlassian] }),
    'tickets views add': () => envelope({ name: 'Tide work', describe: 'x' }),
  });
  const byTestId = await renderWithMesa(
    <FollowViewDialog onFollowed={(name) => saved.push(name)} onCancel={() => {}} />,
    bridge,
  );
  const dialog = () => byTestId('follow-view-dialog')[0]?.textContent ?? '';
  await click(document.getElementById('view-pick-42') ?? undefined);
  expect(dialog()).toContain('3 tickets right now, shown as "Tide team sprint"');
  // The name is optional: empty, the view is named after what it reads; one taken is refused.
  await fill(document.querySelector<HTMLInputElement>('#view-name'), 'SPRINT');
  expect(dialog()).toContain('You already have a view named sprint.');
  expect(byTestId('confirm-follow-view')[0]?.hasAttribute('disabled')).toBe(true);
  await fill(document.querySelector<HTMLInputElement>('#view-name'), 'Tide work');
  expect(dialog()).toContain('shown as "Tide work"');
  await click(byTestId('confirm-follow-view')[0]);
  expect(words(calls)).toContain(
    'tickets views add --board 42 --sprint current --everyone -- Tide work',
  );
  expect(saved).toEqual(['Tide work']);
});

test('the board search asks Jira once typing pauses, without Enter', async () => {
  const { bridge, calls } = fakeBridge({
    'tickets views': () => envelope([]),
    'tickets boards': () => envelope({ site: { id: 'cloud-1', name: 'lantern-cove' }, boards: [] }),
    'sources list': () => envelope({ sources: [atlassian] }),
  });
  await renderWithMesa(<FollowViewDialog onFollowed={() => {}} onCancel={() => {}} />, bridge);
  const searches = () => words(calls).filter((w) => w.startsWith('tickets boards'));
  const before = searches().length;
  for (const typed of ['t', 'ti', 'tide'])
    await fill(document.querySelector<HTMLInputElement>('#ticket-view-search'), typed);
  expect(searches()).toHaveLength(before);
  await act(() => new Promise((resolve) => setTimeout(resolve, 350)));
  expect(searches().slice(before)).toEqual([expect.stringContaining('tide')]);
});

test('a board list the sign-in lacks scopes for offers Reconnect, which signs in and lists them', async () => {
  let scoped = false;
  const { bridge, calls } = fakeBridge({
    'tickets views': () => envelope([]),
    'tickets boards': () =>
      scoped
        ? envelope({
            site: { id: 'cloud-1', name: 'lantern-cove' },
            boards: [{ id: 42, name: 'Tide team', type: 'scrum' }],
          })
        : {
            ok: false,
            error: {
              code: 'invalid_config',
              message:
                'Atlassian needs reconnecting to allow this: run mesa sources connect atlassian',
              details: { connect: 'atlassian' },
            },
          },
    'tickets preview': () =>
      envelope({ describe: 'x', jql: '(sprint = 7) ORDER BY Rank ASC', count: 3, more: false }),
    'sources list': () => envelope({ sources: [atlassian] }),
    'sources connect': () => {
      scoped = true;
      return envelope(atlassian);
    },
  });
  const byTestId = await renderWithMesa(
    <FollowViewDialog onFollowed={() => {}} onCancel={() => {}} />,
    bridge,
  );
  expect(byTestId('source-error')[0]?.textContent).toContain('Atlassian needs reconnecting');
  await click(button('Reconnect'));
  expect(words(calls)).toContain('sources connect atlassian');
  expect(byTestId('source-error')).toHaveLength(0);
  expect(document.getElementById('view-pick-42')).not.toBeNull();
});
