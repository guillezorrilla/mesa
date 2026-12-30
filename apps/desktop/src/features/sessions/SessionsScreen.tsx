import { diffable } from '@mesa/core/browser';
import { ArrowLeft } from 'lucide-react';
import { useRef, useState } from 'react';
import { PageHeader } from '@/components/layout/PageHeader';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { SessionDraftPanel } from '@/features/api/SessionDraftPanel';
import { ChatTabsBar } from '@/features/bots/activity/ChatTabsBar';
import { OpenItemContext } from '@/features/bots/activity/openItem';
import { SlackTip } from '@/features/bots/panel/connectors/slack/SlackTip';
import { companyOf } from '@/features/organization/company';
import { cn } from '@/lib/utils';
import { PromptCard } from './answer/PromptCard';
import { ChatPanel } from './chat/ChatPanel';
import { ChatTip } from './chat/view/ChatTip';
import { SwitchViewDialog } from './chat/view/SwitchViewDialog';
import { crewStamp } from './crew/crewPlan';
import { SessionDialogs } from './dialogs/SessionDialogs';
import { GridToolbar } from './grid/GridToolbar';
import { SessionFilesContext } from './pane/files/sessionFiles';
import { SidePane } from './pane/SidePane';
import { checkoutOf, projectOf } from './pane/sidePanels';
import { SessionStart } from './SessionStart';
import { SelectedSessionBar } from './selected/SelectedSessionBar';
import { SessionActionsMenu } from './selected/SessionActionsMenu';
import { SessionRecovery } from './selected/SessionRecovery';
import { sharingOff } from './share/shareWords';
import { TerminalTiles } from './terminals/TerminalTiles';
import { type SessionsScreenProps, useSessionsScreen } from './useSessionsScreen';

/** The session composer, selected session, and terminal grid share persistent terminal clients. */
export function SessionsScreen(props: SessionsScreenProps = {}) {
  const [host, setHost] = useState<HTMLDivElement | null>(null);
  const screen = useSessionsScreen(props);
  const draftOwners = useRef(new Map<string, Record<string, string>>());
  const { data, look, selected, acting, dialog, setDialog, commands, prompt, insert } = screen;
  const { view, chat, composer, tabs, crew, panels, grid, side, pane, fill, files } = screen;
  const { logs, looked, emptyStart } = screen;
  const project = selected && projectOf(selected);
  return (
    <SessionFilesContext value={files}>
      <section
        data-testid="session-workspace"
        data-chat-workspace={chat || undefined}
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
          {selected && project && pane.changes && (
            <SessionDraftPanel
              draftOwners={draftOwners}
              session={selected.id}
              project={project}
              checkout={checkoutOf(selected)}
              branch={pane.branch}
              changes={pane.changes}
              onLogs={logs ? () => pane.pick('logs') : undefined}
            />
          )}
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
            onClose={screen.closeDialog}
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
              <OpenItemContext value={pane.showItem}>
                <ChatPanel
                  workspaceTools={{
                    host,
                    rows: data ?? [],
                    select: props.onSelectSession,
                    open: () => pane.pick('tools'),
                    back: pane.toSession,
                    crew: () => pane.pick('crew'),
                  }}
                  key={props.selectedSession}
                  sessionId={props.selectedSession}
                  row={selected}
                  acting={acting}
                  sent={prompt.sent}
                  refused={
                    prompt.refused?.id === props.selectedSession ? prompt.refused.text : undefined
                  }
                  onForked={(id, edit) => {
                    props.onSelectSession?.(id);
                    if (edit)
                      void prompt.send(id, edit.text, edit.form, false, undefined, edit.submission);
                    else void look();
                  }}
                  onSend={(text, form, image, submission) => {
                    // What is sent goes to the chat itself.
                    tabs.show();
                    void prompt.send(
                      props.selectedSession ?? '',
                      text,
                      form,
                      false,
                      image,
                      submission,
                    );
                  }}
                  image={prompt.image}
                  onPickImage={() => prompt.pickImage(props.selectedSession ?? '')}
                  onClearImage={prompt.clearImage}
                  onGoals={pane.showGoals}
                  workspace={
                    project ? { project, branch: pane.branch, open: pane.pick } : undefined
                  }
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
              onWebLink={screen.openWebLink}
              onOpenTerminal={commands.openTerminal}
            />
          </div>
        </div>
        <SidePane
          toolsHost={chat ? setHost : undefined}
          onChat={() => view.choose('chat')}
          view={pane}
          rows={data}
          side={side}
          selectedSession={props.selectedSession}
          crew={crew}
          logs={logs}
          shownRun={tabs.shown?.id}
          openRun={screen.openRun}
          suggest={chat ? (text) => composer.current?.(text) ?? false : undefined}
          fill={fill}
        />
      </section>
    </SessionFilesContext>
  );
}
