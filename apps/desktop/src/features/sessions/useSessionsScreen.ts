import type { Config, GridGroup, ProjectRow, SavedPrompt, TreeRow } from '@mesa/core';
import { setupSessionsOf } from '@mesa/core/browser';
import { useEffect, useEffectEvent, useRef, useState } from 'react';
import { type RunTab, useChatTabs } from '@/features/bots/activity/useChatTabs';
import type { FileRequest } from '@/features/files/quick/useQuickOpen';
import { useSessionLogs } from '@/features/logs/local/useSessionLogs';
import type { ProjectAddRequest } from '@/features/projects/add/AddProjectMenu';
import { type CommandError, useRun } from '@/lib/calls/useCommand';
import { useWakeShown } from './awake/useWakeShown';
import type { FillComposer } from './chat/composer/ChatComposer';
import { useSessionView } from './chat/view/useSessionView';
import type { CrewActions } from './crew/CrewPanel';
import type { OpenDialog } from './dialogs/SessionDialogs';
import { useDialogRequest } from './dialogs/useDialogRequest';
import { useGrid } from './grid/useGrid';
import { useSessionFiles } from './pane/files/useSessionFiles';
import { projectOf } from './pane/sidePanels';
import { useSidePane } from './pane/useSidePane';
import { useSidePanel } from './pane/useSidePanel';
import { usePromptInsert } from './selected/prompt/usePromptInsert';
import { useSessionPrompt } from './selected/prompt/useSessionPrompt';
import type { SharingRules } from './share/shareWords';
import { useTerminalPanels } from './terminals/useTerminalPanels';
import { useLookForSelected } from './useLookForSelected';
import { usePastSession } from './usePastSession';
import { useSelectionVersion } from './useSelectionVersion';
import { useSessionAct } from './useSessionAct';
import { useSessionCommands } from './useSessionCommands';
import { useSessions } from './useSessions';

/** What the app gives the Sessions screen. */
export type SessionsScreenProps = {
  selectedSession?: string;
  onAddProject?: (request: ProjectAddRequest) => void;
  projects?: readonly ProjectRow[];
  projectsError?: CommandError;
  onRetryProjects?: () => void;
  /** Reads the projects again, after the Logs panel hides itself for one. */
  onProjectsChanged?: () => void;
  onRowsChange?: (rows: TreeRow[]) => void;
  /** Called once the first look has answered, rows or a failure. */
  onLoaded?: () => void;
  /** Whether a session no one has named is named by itself. */
  names?: boolean;
  onSessions?: () => void;
  onProject?: (project: string) => void;
  archiveSessionRequest?: { count: number; ids: string[] };
  dependencySessionRequest?: { count: number; ids: string[] };
  shareSessionRequest?: { count: number; ids: string[] };
  terminalPreferences?: Config['terminal'];
  sharing?: SharingRules;
  savedPrompts?: readonly SavedPrompt[];
  promptInsertRequest?: { session: string; text: string };
  onSelectSession?: (id: string) => void;
  /** A new one asks for Quick Open over the selected session's files, or for one to open. */
  fileRequest?: FileRequest;
  gridMode?: boolean;
  gridGroups?: GridGroup[];
  onGridGroupsChanged?: () => void;
};

/** The Sessions screen's state: its rows, the selected session's view and pane, and its dialogs. */
export function useSessionsScreen(props: SessionsScreenProps) {
  const { data: board, loaded, look } = useSessions(props.names);
  const rowsChanged = useEffectEvent((rows: TreeRow[]) => props.onRowsChange?.(rows));
  useEffect(() => {
    if (board) rowsChanged(board);
  }, [board]);
  const firstLoaded = useEffectEvent(() => props.onLoaded?.());
  useEffect(() => {
    if (loaded) firstLoaded();
  }, [loaded]);
  const [dialog, setDialog] = useState<OpenDialog>();
  const lookedFor = useLookForSelected(props.selectedSession, board, look);
  const missing = lookedFor && !board?.some((row) => row.id === props.selectedSession);
  const past = usePastSession(missing ? props.selectedSession : undefined);
  const looked = lookedFor && (!missing || past !== undefined);
  const data = board && past?.row ? [...board, past.row] : board;
  useDialogRequest(props.archiveSessionRequest, data, 'archive', setDialog);
  useDialogRequest(props.dependencySessionRequest, data, 'dependency', setDialog);
  useDialogRequest(props.shareSessionRequest, data, 'share', setDialog);
  const close = () => setDialog(undefined);
  const run = useRun();
  const panels = useTerminalPanels(data, props.selectedSession, props.gridMode);
  const selected = data?.find((row) => row.id === props.selectedSession);
  const insert = usePromptInsert(props.promptInsertRequest, selected?.id);
  const selectionVersion = useSelectionVersion(props.selectedSession);
  const { acting, act, once } = useSessionAct(look);
  const prompt = useSessionPrompt({
    act,
    selectedSession: props.selectedSession,
    selectionVersion,
    openDialog: setDialog,
    closeDialog: close,
  });
  const side = useSidePanel(props.selectedSession, selected && (projectOf(selected) ?? ''));
  /** Opens it in `place`, or without one where the setting says. */
  const openWebLink = (
    session: string,
    url: string,
    place = props.terminalPreferences?.webLinks,
  ) => {
    if (place === 'default') {
      void run('browser.external', { url });
      return;
    }
    side.requestBrowser(session, url);
    props.onSelectSession?.(session);
  };
  const files = useSessionFiles({
    rows: data,
    selectedSession: props.selectedSession,
    onSelectSession: props.onSelectSession,
    onWebLink: openWebLink,
    onPreview: (session, page) => {
      side.requestPreview(session, page);
      props.onSelectSession?.(session);
    },
  });
  const view = useSessionView(selected, props.terminalPreferences?.sessionView ?? 'terminal', act);
  const chat = Boolean(props.selectedSession) && view.view === 'chat';
  const commands = useSessionCommands({
    act,
    once,
    look,
    closeDialog: close,
    rows: data,
    selectedSession: props.selectedSession,
    selectionVersion,
    onSelectSession: props.onSelectSession,
    onSessions: props.onSessions,
  });
  useWakeShown(selected, commands.wake);
  const logs = useSessionLogs({
    row: selected,
    projects: props.projects,
    open: side.open === 'logs',
    prompt: { put: insert.putPrompt, show: insert.showPrompt },
    openSession: commands.open,
    onHidden: () => {
      side.close();
      props.onProjectsChanged?.();
    },
  });
  const pane = useSidePane({
    row: selected,
    side,
    logs,
    chat,
    onOpenFile: (target) => selected && files.open(selected.id, target),
    fileRequest: props.fileRequest,
  });
  // No terminal or chat to sit beside (queued, ended, no window): the pane fills under the bar.
  const fill =
    (Boolean(pane.open) || pane.area) &&
    !chat &&
    !panels.liveRows.some((row) => row.id === props.selectedSession);
  const grid = useGrid({ panels, act, onGroupsChanged: props.onGridGroupsChanged });
  /** What the Crew panel and a coordinator's chat cards do to a worker. */
  const crew: CrewActions = {
    send: (id, text, form) => prompt.send(id, text, form),
    stop: commands.stop,
    select: (id) => props.onSelectSession?.(id),
    setupsOf: (id) => setupSessionsOf(data ?? [], id),
  };

  const composer = useRef<FillComposer>(null);
  const tabs = useChatTabs(props.selectedSession);
  const emptyStart = !props.selectedSession && !props.gridMode;
  /** Shows one of a bot's runs in its session's chat. */
  const openRun = (session: string, run?: RunTab) => {
    tabs.open(session, run);
    if (session !== props.selectedSession) props.onSelectSession?.(session);
    else if (!chat) view.choose('chat');
  };
  return {
    data,
    look,
    looked,
    selected,
    acting,
    dialog,
    setDialog,
    closeDialog: close,
    commands,
    prompt,
    insert,
    view,
    chat,
    composer,
    tabs,
    crew,
    panels,
    grid,
    side,
    pane,
    fill,
    files,
    logs,
    emptyStart,
    openWebLink,
    openRun,
  };
}
