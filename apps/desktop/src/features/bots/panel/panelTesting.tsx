import type { Bot, BotDetail, BotItem, TreeRow } from '@mesa/core';
import { act } from 'react';
import { FileTabsRoot } from '@/features/files/tabs/useFileTabs';
import { SidePane } from '@/features/sessions/pane/SidePane';
import { useSidePane } from '@/features/sessions/pane/useSidePane';
import { useSidePanel } from '@/features/sessions/pane/useSidePanel';
import {
  click,
  envelope,
  fakeBridge,
  itemGroups,
  managedRow,
  PROJECTS,
  renderWithMesa,
  testBot,
  testBotDetail,
} from '@/lib/testing';
import { NavigateContext } from '@/lib/window/useNavigate';
import type { WorkspaceView } from '@/lib/window/workspaceView';
import { BotDialogs } from '../dialogs/BotDialogs';
import { BotsContext, useBots } from '../useBots';

const NO_CREW = { send: () => {}, stop: () => {}, select: () => {}, setupsOf: () => [] };
export const scout = testBot('scout', { project: 'lantern-cove' });
export const home = managedRow('aaaaaaaa', { bot: 'scout', home: true });
export const worker = managedRow('bbbbbbbb', {
  bot: 'scout',
  parent: 'aaaaaaaa',
  goal: 'Fix the clock',
});

/** The side pane of `selected`, with the app's dialogs, over `bot` and its work. */
export async function showPanel(
  of: {
    bot?: Bot;
    detail?: Partial<BotDetail>;
    items?: BotItem[];
    sessions?: TreeRow[];
    selected?: string;
    /** Takes a text for the chat's message box. */
    suggest?: (text: string) => boolean;
  } = {},
  answers: Parameters<typeof fakeBridge>[0] = {},
  platform: Parameters<typeof renderWithMesa>[2] = undefined,
) {
  const { bot = scout, sessions = [home], selected = 'aaaaaaaa' } = of;
  const views: WorkspaceView[] = [];
  const runs: unknown[][] = [];
  const { bridge, calls } = fakeBridge({
    'bots list': () => envelope([bot]),
    'bots show': () => envelope(testBotDetail(bot, of.detail)),
    'bots items': () => envelope(itemGroups(bot.name, of.items ?? [])),
    'bots proposals': () => envelope([]),
    reports: () => envelope({ enabled: true, reports: [], questions: [] }),
    'automations status': () => envelope({ loaded: true, installed: true, runs: [] }),
    ...answers,
  });
  function Screen() {
    const bots = useBots({ sessions, navigateLatest: (view) => views.push(view) });
    return (
      <NavigateContext value={(view) => views.push(view)}>
        <BotsContext value={bots}>
          <FileTabsRoot>
            <Pane />
          </FileTabsRoot>
          <BotDialogs projects={PROJECTS} />
        </BotsContext>
      </NavigateContext>
    );
  }
  function Pane() {
    const row = sessions.find(({ id }) => id === selected);
    const side = useSidePanel(selected, row?.project ?? '');
    const view = useSidePane({ row, side, onOpenFile: () => {} });
    return (
      <SidePane
        view={view}
        rows={sessions}
        side={side}
        selectedSession={selected}
        crew={NO_CREW}
        suggest={of.suggest}
        openRun={(...run) => runs.push(run)}
      />
    );
  }
  const byTestId = await renderWithMesa(<Screen />, bridge, platform);
  const asked = (command: string) =>
    calls
      .filter((args) => args.slice(1).join(' ').startsWith(command))
      .map((args) => args.slice(1));
  return { byTestId, asked, views, runs };
}
export const named = (label: string) =>
  document.querySelector<HTMLElement>(`[aria-label="${label}"]`) ?? undefined;
export const button = (text: string, within: ParentNode = document) =>
  [...within.querySelectorAll<HTMLElement>('button, [role^="menuitem"]')].find((each) =>
    each.textContent?.trim().startsWith(text),
  );
export const panel = () => named("Scout's panel");
export const group = (name: string) =>
  document.querySelector<HTMLElement>(`[data-group="${name}"]`);
/** Opens a page of the bot's settings, by the gear. */
export async function openPage(name: string) {
  await click(named('Settings'));
  await click(button(name, document.querySelector('[data-testid="bot-settings"]') ?? undefined));
}
/** Opens a tab of the panel: with automatic activation, focus picks it. */
export const openTab = (name: string) => act(async () => button(name, named('Bot'))?.focus());
