import type { Bot, TreeRow } from '@mesa/core';
import { act } from 'react';
import { UnreadContext } from '@/features/sessions/useUnread';
import { fakeBridge, managedRow, PROJECTS, renderWithMesa, testBotDetail } from '@/lib/testing';
import { envelope } from '@/lib/testing/replies';
import type { WorkspaceView } from '@/lib/window/workspaceView';
import { BotDialogs } from './dialogs/BotDialogs';
import { BotsGroup } from './sidebar/BotsGroup';
import { BotsContext, projectSessions, useBots } from './useBots';

/** The group and its dialogs over `bots`, with what was opened and what was asked of the CLI. */
export async function show(
  bots: Bot[],
  sessions: TreeRow[] = [],
  answers: Parameters<typeof fakeBridge>[0] = {},
  shown = 'bbbbbbbb',
  /** The project in view; none when empty. */
  project = 'lantern-cove',
) {
  const views: WorkspaceView[] = [];
  const archived: string[] = [];
  const { bridge, calls } = fakeBridge({
    'bots list': () => envelope(bots),
    'bots groups': () => envelope({ groups: [] }),
    'bots avatars': () => envelope({ animals: [], colors: [], ids: [], pick: 'owl-teal' }),
    'bots show': (args) =>
      envelope(testBotDetail(bots.find(({ name }) => name === args.at(-1)) ?? (bots[0] as Bot))),
    'automations status': () => envelope({ installed: true, loaded: true, runs: [] }),
    'bots chat': () => envelope({ ...managedRow('cccccccc'), home: 'started', receipt: null }),
    ...answers,
  });
  function Screen() {
    const value = useBots({ sessions, navigateLatest: (view) => views.push(view) });
    return (
      <BotsContext value={value}>
        <UnreadContext
          value={{
            unread: (row) => row.managed && row.unread === true,
            mark: () => {},
            toggleShown: () => {},
          }}
        >
          <BotsGroup
            view={{ kind: 'session', id: shown }}
            onView={(view) => views.push(view)}
            onArchiveSession={(id) => archived.push(id)}
          />
        </UnreadContext>
        <i data-testid="in-projects">{projectSessions(sessions, value.bots).length}</i>
        <BotDialogs projects={PROJECTS} project={project || undefined} />
      </BotsContext>
    );
  }
  const byTestId = await renderWithMesa(<Screen />, bridge);
  const asked = (command: string) =>
    calls.filter((args) => args.slice(1).join(' ').startsWith(command));
  return { byTestId, views, archived, asked };
}
export const named = (label: string) =>
  document.querySelector<HTMLElement>(`[aria-label="${label}"]`) ?? undefined;
export const button = (text: string) =>
  [
    ...document.querySelectorAll<HTMLElement>(
      'button, [role="menuitem"], [role="menuitemcheckbox"]',
    ),
  ].find((each) => each.textContent?.trim() === text);
/** The pause after which a change is checked, and its answer. */
export const settled = () => act(async () => new Promise((done) => setTimeout(done, 250)));
