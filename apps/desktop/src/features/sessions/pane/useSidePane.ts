import type { TreeRow } from '@mesa/core';
import { FIXED_SHORTCUTS } from '@mesa/core/browser';
import { useBotsContext } from '@/features/bots/useBots';
import { selectedText } from '@/features/files/editor/monaco/loadMonaco';
import { type FileRequest, useQuickOpen } from '@/features/files/quick/useQuickOpen';
import type { FileAsked } from '@/features/files/search/useFileSearch';
import type { FileTarget } from '@/features/files/tabs/tab';
import { useCheckoutBranch } from '@/features/git/branch/useCheckoutBranch';
import type { LogsActions } from '@/features/logs/local/useSessionLogs';
import { useBranchPr } from '@/features/prs/checks/useBranchPr';
import { useShortcutKeys } from '@/lib/keyboard/useShortcutKeys';
import { usePaneFocus } from './keyboard/usePaneFocus';
import type { PanelTarget, SidePanelId } from './panelTypes';
import { branchOf, checkoutOf, panelOf, projectOf, SIDE_PANELS } from './sidePanels';
import { useCoordinates } from './useCoordinates';
import { usePaneLayout } from './usePaneLayout';
import { useSelfOpening } from './useSelfOpening';
import type { useSidePanel } from './useSidePanel';

/** The panels a slim column is enough for. */
const LISTS: readonly SidePanelId[] = ['files', 'search', 'git', 'checks'];

/**
 * The selected session's side pane (CONTEXT.md, Side pane): the panels it can show, where the pane
 * sits, the keyboard's way between it and the session, and its keys: one per panel, Mod+P for Quick
 * Open, Mod+J across, Mod+Shift+M for the full width. `side` holds what is open.
 */
export function useSidePane(props: {
  row?: TreeRow;
  side: ReturnType<typeof useSidePanel>;
  logs?: LogsActions;
  /** The session shows as a chat, which has what was shared with it above its messages. */
  chat?: boolean;
  /** Opens a file of the session's beside it. */
  onOpenFile: (target: FileTarget) => void;
  /** A new one asks for Quick Open, or for a file to open. */
  fileRequest?: FileRequest;
}) {
  const { row, side, logs } = props;
  const coordinates = useCoordinates(row?.id, row?.lastState.state);
  const bot = useBotsContext()?.ofSession(row?.id);
  const project = row && projectOf(row);
  const checked = useCheckoutBranch(project, row && checkoutOf(row), side.open);
  const branch = checked ? checked.branch : row && branchOf(row);
  const { pr } = useBranchPr(project, branch, side.open === 'checks');
  const facts = row && {
    row,
    chat: props.chat,
    coordinates,
    bot,
    logs,
    branch,
    pr,
    work: checked?.work,
  };
  const column = row ? side.open : undefined;
  const area = Boolean(row) && side.area;
  const layout = usePaneLayout(project, {
    area,
    column: Boolean(column),
    list: column !== undefined && LISTS.includes(column),
  });
  // A slim window shows one of the two: what is read, until it is put away.
  const open = layout.slim && area ? undefined : column;
  const available = SIDE_PANELS.filter((panel) => facts && panel.available(facts));
  /** What shows, in the column and in the file area. */
  const shown = [open, area ? side.tool : undefined].filter((id) => id !== undefined);
  /** The column's icons; an open one stays listed while what it needs is read again. */
  const listed = SIDE_PANELS.filter(
    (panel) => available.includes(panel) || shown.includes(panel.id),
  ).map((panel) => ({
    ...panel,
    ...(facts && panel.face?.(facts)),
    marked: facts && panel.mark?.(facts),
  }));
  const alerts = Object.fromEntries(
    available.map((panel) => [panel.id, facts && panel.alert?.(facts)]),
  ) as Partial<Record<SidePanelId, string>>;
  const covers = (Boolean(open) || area) && (layout.full || layout.narrow);

  const { session, pane, ask } = usePaneFocus(covers);

  /** Shows a panel; a slim window has no room for the column beside the file area. */
  const pick = (panel: SidePanelId, target?: PanelTarget) => {
    side.show(panel, target);
    if (layout.slim && area && panelOf(panel).place === 'column') side.files.hide();
  };
  useSelfOpening({ row, bot, side, pick, chat: Boolean(props.chat), narrow: layout.narrow });
  const show = (panel: SidePanelId, target?: PanelTarget) => {
    pick(panel, target);
    ask({ to: panelOf(panel).place });
  };
  const search = (asked: FileAsked) => pick('search', { searchTarget: asked });
  const hasFiles = available.some(({ id }) => id === 'files');
  const quickOpen = useQuickOpen({
    has: hasFiles,
    request: props.fileRequest,
    onOpen: props.onOpenFile,
  });
  const toSession = () => {
    if (layout.full) layout.setFull(false);
    if (layout.narrow) side.hide();
    ask({ to: 'session' });
  };
  /** Closes the column, or puts the file area away: the keyboard goes to what is left. */
  const close = () => {
    side.close();
    ask({ to: area ? 'area' : 'session' });
  };
  const closeArea = () => {
    side.files.hide();
    ask({ to: column ? 'column' : 'session' });
  };
  /** Across to the other: a pane put away in a narrow window comes back, a closed one stays closed. */
  const cross = () => {
    if (pane.current?.contains(document.activeElement)) toSession();
    else if (open || area) ask({ to: 'pane' });
    else if (side.files.state().tabs.length) {
      const { active } = side.files.state();
      if (active) side.files.show(active);
      ask({ to: 'area' });
    } else if (side.current?.kept.length) show(side.current.panel);
  };
  useShortcutKeys([
    // Before the panel's own, which would leave the selection behind.
    ...(hasFiles
      ? [[FIXED_SHORTCUTS.findInFiles, () => search({ query: selectedText() })] as const]
      : []),
    ...available.map((panel) => [panel.shortcut, () => show(panel.id)] as const),
    [FIXED_SHORTCUTS.focusPane, cross],
    ...(open || area
      ? [[FIXED_SHORTCUTS.fullPane, () => layout.setFull(!layout.full)] as const]
      : []),
  ]);

  const last = side.current?.panel;
  const columns = available.filter(({ place }) => place === 'column');
  const first = columns.find((panel) => panel.id === last) ?? columns[0];
  return {
    session,
    pane,
    /** The column's panel. */
    open,
    area,
    listed,
    alerts,
    /** The branch its checkout is on, and that branch's open pull request. */
    branch,
    changes: checked?.changes,
    pr,
    layout,
    covers,
    /** Shows a panel from the switch or the menu: the keyboard stays where it is. */
    pick,
    showItem: (item: string) => pick('bot', { botTarget: { item } }),
    showGoals: available.some(({ id }) => id === 'bot')
      ? () => show('bot', { botTarget: { tab: 'goals' } })
      : undefined,
    toSession,
    close,
    closeArea,
    search,
    /** Quick Open over the session's files; its `show` is none for a session with no files. */
    quickOpen,
    /** Back to the column where a slim window has the file area over it. */
    toColumn: layout.slim && area && first ? () => show(first.id) : undefined,
    /** The session bar's button, none with no panel to show. */
    button: first && {
      open: Boolean(open),
      left: layout.left,
      alert: open ? undefined : Object.values(alerts).find(Boolean),
      toggle: () => (open ? side.close() : pick(first.id)),
    },
  };
}

export type SidePaneView = ReturnType<typeof useSidePane>;
