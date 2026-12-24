import type { Config, GridGroup, ProjectRow, SavedPrompt, TreeRow } from '@mesa/core';
import { diffable, setupSessionsOf } from '@mesa/core/browser';
import { ArrowLeft } from 'lucide-react';
import { useEffect, useEffectEvent, useRef, useState } from 'react';
import { PageHeader } from '@/components/layout/PageHeader';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { ChatTabsBar } from '@/features/bots/activity/ChatTabsBar';
import { OpenItemContext } from '@/features/bots/activity/openItem';
import { useChatTabs } from '@/features/bots/activity/useChatTabs';
import { SlackTip } from '@/features/bots/panel/connectors/slack/SlackTip';
import { useSessionLogs } from '@/features/logs/local/useSessionLogs';
import { companyOf } from '@/features/organization/company';
import type { ProjectAddRequest } from '@/features/projects/add/AddProjectMenu';
import { type CommandError, useRun } from '@/lib/calls/useCommand';
import { cn } from '@/lib/utils';
import { PromptCard } from './answer/PromptCard';
import { useWakeShown } from './awake/useWakeShown';
import { ChatPanel } from './chat/ChatPanel';
import type { FillComposer } from './chat/composer/ChatComposer';
import { ChatTip } from './chat/view/ChatTip';
import { SwitchViewDialog } from './chat/view/SwitchViewDialog';
import { useSessionView } from './chat/view/useSessionView';
import type { CrewActions } from './crew/CrewPanel';
import { crewStamp } from './crew/crewPlan';
import { type OpenDialog, SessionDialogs } from './dialogs/SessionDialogs';
import { useDialogRequest } from './dialogs/useDialogRequest';
import { GridToolbar } from './grid/GridToolbar';
import { useGrid } from './grid/useGrid';
import { SidePane } from './pane/SidePane';
import { SessionFilesContext, useSessionFiles } from './pane/sessionFiles';
import { projectOf } from './pane/sidePanels';
import { useSidePane } from './pane/useSidePane';
import { useSidePanel } from './pane/useSidePanel';
import { SessionStart } from './SessionStart';
import { usePromptInsert } from './selected/prompt/usePromptInsert';
import { useSessionPrompt } from './selected/prompt/useSessionPrompt';
import { SelectedSessionBar } from './selected/SelectedSessionBar';
import { SessionActionsMenu } from './selected/SessionActionsMenu';
import { SessionRecovery } from './selected/SessionRecovery';
import { type SharingRules, sharingOff } from './share/shareWords';
import { TerminalTiles } from './terminals/TerminalTiles';
import { useTerminalPanels } from './terminals/useTerminalPanels';
import { useLookForSelected } from './useLookForSelected';
import { useSelectionVersion } from './useSelectionVersion';
import { useSessionAct } from './useSessionAct';
import { useSessionCommands } from './useSessionCommands';
import { useSessions } from './useSessions';

/** The session composer, selected session, and terminal grid share persistent terminal clients. */
export function SessionsScreen(
  props: {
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
    /** A new one asks for the field that finds a file of the selected session. */
    findFileRequest?: object;
    gridMode?: boolean;
    gridGroups?: GridGroup[];
    onGridGroupsChanged?: () => void;
  } = {},
) {
  const { data, loaded, look } = useSessions(props.names);
  useEffect(() => {
    if (data) props.onRowsChange?.(data);
  }, [data, props.onRowsChange]);
  useEffect(() => {
    if (loaded) props.onLoaded?.();
  }, [loaded, props.onLoaded]);
  const [dialog, setDialog] = useState<OpenDialog>();
  const looked = useLookForSelected(props.selectedSession, data, look);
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
  const files = useSessionFiles({
    rows: data,
    selectedSession: props.selectedSession,
    onSelectSession: props.onSelectSession,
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
  const pane = useSidePane({ row: selected, side, logs, chat });
  const findFile = useEffectEvent(() => pane.findFile?.());
  useEffect(() => {
    if (props.findFileRequest) findFile();
  }, [props.findFileRequest]);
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
  return (
    <SessionFilesContext value={files}>
      <section
        data-testid="session-workspace"
        data-returns-focus
        data-room
        className={cn(
          (props.selectedSession || emptyStart) && 'relative flex h-full min-h-0',
          fill ? 'flex-col' : pane.layout.left && 'flex-row-reverse',
        )}
      >
        <div
          ref={pane.session}
          inert={pane.covers}
          className={
            props.selectedSession || emptyStart
              ? cn('flex min-h-0 min-w-0 flex-col', fill ? 'shrink-0' : 'flex-1')
              : 'space-y-4'
          }
        >
          {emptyStart ? (
            <SessionStart
              projects={props.projects}
              projectsError={props.projectsError}
              onRetryProjects={props.onRetryProjects}
              disabled={acting}
              onOpen={commands.open}
              onAddProject={props.onAddProject}
            />
          ) : props.selectedSession ? (
            <SelectedSessionBar
              sessionId={props.selectedSession}
              row={selected}
              projects={props.projects}
              acting={acting}
              pane={pane.button}
              onFindFile={pane.findFile}
              onProject={props.onProject}
              onSessions={props.onSessions}
              onSwap={commands.swap}
              onDialog={setDialog}
              view={view.available ? view.view : undefined}
              switching={view.switching}
              onView={view.choose}
            >
              {selected && (
                <SessionActionsMenu
                  row={selected}
                  acting={acting}
                  commands={commands}
                  prompt={prompt}
                  insert={insert}
                  savedPrompts={props.savedPrompts}
                  sharingOff={sharingOff(selected, props.sharing, props.projects)}
                  onDialog={setDialog}
                />
              )}
            </SelectedSessionBar>
          ) : props.gridMode ? (
            <PageHeader
              title="Terminal grid"
              description="Live sessions in separate tiles, grouped by project."
            >
              <Button variant="outline" onClick={props.onSessions}>
                <ArrowLeft aria-hidden /> Sessions
              </Button>
            </PageHeader>
          ) : null}
          <ChatTip
            row={selected}
            terminal={view.available && view.view === 'terminal'}
            onChat={() => view.choose('chat')}
          />
          <SlackTip row={selected} />
          {chat && props.selectedSession && (
            <ChatTabsBar session={props.selectedSession} tabs={tabs} />
          )}
          {props.gridMode && (
            <>
              <GridToolbar
                live={panels.liveRows}
                panels={panels.panels}
                groups={props.gridGroups ?? []}
                project={grid.project}
                busy={acting}
                onProject={grid.chooseProject}
                onAdd={panels.add}
                onAddProject={grid.addProject}
                onSave={grid.saveGroup}
                onOpenGroup={grid.openGroup}
                onRemoveGroup={grid.removeGroup}
              />
              {grid.notice && <Muted role="status">{grid.notice}</Muted>}
            </>
          )}
          {view.asking && (
            <SwitchViewDialog
              to={view.asking}
              disabled={acting}
              onConfirm={view.confirm}
              onCancel={view.cancel}
            />
          )}
          <SessionDialogs
            dialog={dialog}
            rows={data ?? []}
            selectedSession={props.selectedSession}
            acting={acting}
            commands={commands}
            sharingOff={(row) => sharingOff(row, props.sharing, props.projects)}
            company={companyOf(props.sharing)}
            onShared={() => void look()}
            onSend={prompt.send}
            onClose={close}
          />
          {props.selectedSession ? (
            <SessionRecovery
              row={selected}
              loaded={looked}
              acting={acting}
              onResume={commands.resume}
              onWake={commands.wake}
              onDialog={setDialog}
            />
          ) : null}
          {/* In chat the card sits at the chat's bottom. */}
          <PromptCard row={chat ? undefined : selected} />
          {props.gridMode && panels.panels.length === 0 && (
            <Muted>No tiles open. Choose a live session or reopen a saved group.</Muted>
          )}
          <div
            className={
              props.selectedSession
                ? 'flex min-h-0 flex-1'
                : props.gridMode
                  ? 'grid gap-3 lg:grid-cols-2'
                  : 'space-y-4'
            }
          >
            {chat && props.selectedSession && (
              <OpenItemContext value={side.showItem}>
                <ChatPanel
                  key={props.selectedSession}
                  sessionId={props.selectedSession}
                  row={selected}
                  acting={acting}
                  sent={prompt.sent}
                  refused={
                    prompt.refused?.id === props.selectedSession ? prompt.refused.text : undefined
                  }
                  onSend={(text, form, image) => {
                    // What is sent goes to the chat itself.
                    tabs.show();
                    void prompt.send(props.selectedSession ?? '', text, form, false, image);
                  }}
                  image={prompt.image}
                  onPickImage={() => prompt.pickImage(props.selectedSession ?? '')}
                  onClearImage={prompt.clearImage}
                  onOpenDiff={selected && diffable(selected) ? () => pane.pick('diff') : undefined}
                  terminal={props.terminalPreferences}
                  crew={crew}
                  crewStamp={crewStamp(selected, data)}
                  onTerminal={() => view.choose('terminal')}
                  fillRef={composer}
                  run={tabs.shown}
                />
              </OpenItemContext>
            )}
            <TerminalTiles
              rows={data}
              panels={panels}
              selectedSession={props.selectedSession}
              covered={chat}
              gridMode={props.gridMode}
              gridProject={grid.project}
              terminalPreferences={props.terminalPreferences}
              projects={props.projects}
              acting={acting}
              onFileLink={(session, target, way) => void files.follow(target, way, session)}
              onWebLink={(session, url) => {
                if (props.terminalPreferences?.webLinks === 'default') {
                  void run('browser.external', { url });
                  return;
                }
                side.requestBrowser(session, url);
                props.onSelectSession?.(session);
              }}
              onOpenTerminal={commands.openTerminal}
            />
          </div>
        </div>
        <SidePane
          view={pane}
          rows={data}
          side={side}
          selectedSession={props.selectedSession}
          crew={crew}
          logs={logs}
          shownRun={tabs.shown?.id}
          openRun={(session, run) => {
            tabs.open(session, run);
            if (session !== props.selectedSession) props.onSelectSession?.(session);
            else if (!chat) view.choose('chat');
          }}
          suggest={chat ? (text) => composer.current?.(text) ?? false : undefined}
          fill={fill}
        />
      </section>
    </SessionFilesContext>
  );
}
