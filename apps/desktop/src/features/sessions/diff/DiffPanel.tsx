import { counted } from '@mesa/core/browser';
import { GitBranch, MessageSquarePlus, NotebookPen, RefreshCw } from 'lucide-react';
import { memo, use } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { Stat } from '@/components/figures/Stat';
import { Muted } from '@/components/text/Muted';
import { wayOf } from '@/features/files/useOpenFile';
import { DiffViewToggles } from '@/features/git/diff/DiffViewToggles';
import { GitDiffFiles } from '@/features/git/diff/GitDiffFiles';
import { cn } from '@/lib/utils';
import { GuardrailDialog } from '../dialogs/GuardrailDialog';
import { SessionFilesContext } from '../pane/files/sessionFiles';
import { PanelBody } from '../pane/PanelBody';
import { DiffBasePicker } from './DiffBasePicker';
import { NotesListPanel } from './NotesListPanel';
import { OpenFileButton } from './OpenFileButton';
import { SendNotesMenu } from './SendNotesMenu';
import { useDiffPanel } from './useDiffPanel';

/**
 * Everything the selected session changed since it left its base branch, beside its terminal:
 * the changed files and the open one's diff. A new session `state` (it went idle, or started
 * working) reads the changes again.
 */
export const DiffPanel = memo(function DiffPanel(props: {
  sessionId: string;
  /** The session's project and checkout (none: the main one), whose branches the base menu offers. */
  project: string;
  checkout?: string | undefined;
  branch?: string;
  state: string;
  /** Over the whole session area: side by side, with a wider file list. */
  full?: boolean;
}) {
  const panel = useDiffPanel(props);
  const sessionFiles = use(SessionFilesContext);
  const { changes, data, files, view, file, notes, lineNotes, showNotes, added, removed } = panel;
  return (
    <PanelBody label="Session changes" onKeyDown={view.walk}>
      <header className="shrink-0 border-b">
        <div className="flex flex-wrap items-center gap-2 px-3 pt-2.5 pb-2">
          <p className="flex min-w-0 flex-1 basis-48 items-center gap-1.5 text-sm">
            <GitBranch aria-hidden className="size-4 shrink-0 text-state-working" />
            <span className="truncate font-mono font-medium" title={panel.label}>
              {panel.label}
            </span>
            {panel.base && (
              <span className="shrink-0 text-muted-foreground">
                since{' '}
                <DiffBasePicker
                  project={props.project}
                  checkout={props.checkout}
                  base={panel.base}
                  onPick={panel.setBase}
                />
              </span>
            )}
          </p>
          <div className="ml-auto flex items-center gap-2">
            <SendNotesMenu
              count={notes.toSend()}
              fileCount={file ? notes.toSend(file.path) : 0}
              busy={notes.acting}
              recipients={notes.recipients}
              onSend={({ to, onlyFile }) =>
                void notes.send({
                  ...(to ? { to } : {}),
                  ...(onlyFile && file ? { path: file.path } : {}),
                })
              }
            />
            <IconButton
              label={showNotes ? 'Hide notes' : 'Show notes'}
              icon={NotebookPen}
              active={showNotes}
              onClick={panel.toggleNotes}
            />
            <IconButton
              label="Refresh changes"
              icon={RefreshCw}
              disabled={changes.busy}
              className={cn(changes.busy && '[&_svg]:animate-spin')}
              onClick={panel.refresh}
            />
            <DiffViewToggles view={view} />
          </div>
        </div>
        {data && (
          <div className="flex items-center gap-3 px-3 pb-2.5 text-xs text-muted-foreground">
            <span>{counted(data.ahead, 'commit')}</span>
            <span>{counted(files.length, 'file')}</span>
            <Stat added={added} removed={removed} />
            {data.omitted > 0 && (
              <span className="text-state-waiting">
                {counted(data.omitted, 'more new file')} not shown
              </span>
            )}
            <SplitBar added={added} removed={removed} />
          </div>
        )}
      </header>
      {!data ? (
        <Muted className="grid flex-1 place-items-center px-6 text-center">
          {changes.error
            ? `Could not read this session's changes: ${changes.error.message}`
            : 'Reading changes...'}
        </Muted>
      ) : !file ? (
        <div className="grid flex-1 place-content-center gap-1 px-6 text-center">
          <p className="text-sm font-medium">No changes since {data.base}</p>
          <Muted size="xs">
            Commits, edits and new files show up here as the session makes them.
          </Muted>
        </div>
      ) : (
        <GitDiffFiles
          view={view}
          fontSize={panel.fontSize}
          wide={Boolean(props.full)}
          before={lineNotes.before}
          slots={lineNotes.slots}
          onOpenFile={({ path, status, firstLine: line }, event) => {
            if (status !== 'D') sessionFiles?.open(props.sessionId, { path, line }, wayOf(event));
          }}
          listFooter={
            showNotes && (
              <NotesListPanel
                notes={notes.notes}
                busy={notes.acting}
                nameOf={notes.nameOf}
                onJump={panel.jumpTo}
                onCopy={() => void panel.copyAll()}
                onClearSent={() => void notes.clearSent()}
              />
            )
          }
          actions={
            <>
              <IconButton
                label="Add file note"
                icon={MessageSquarePlus}
                size="icon-xs"
                onClick={lineNotes.addFileNote}
              />
              {file.status !== 'D' && (
                <OpenFileButton session={props.sessionId} path={file.path} line={file.firstLine} />
              )}
            </>
          }
        />
      )}
      {notes.ask && (
        <GuardrailDialog
          action="send"
          about={`these notes to ${notes.nameOf(notes.ask.send.to ?? props.sessionId)}`}
          check={notes.ask.check}
          disabled={notes.acting}
          onConfirm={() => void notes.send(notes.ask?.send, true)}
          onCancel={notes.cancelAsk}
        />
      )}
    </PanelBody>
  );
});

/** The whole change's weight as one thin bar: green for added lines, red for removed. */
function SplitBar(props: { added: number; removed: number }) {
  const total = props.added + props.removed;
  if (!total) return null;
  return (
    <span aria-hidden className="ml-auto flex h-1.5 w-24 overflow-hidden rounded-full bg-muted">
      <span className="bg-state-idle" style={{ width: `${(props.added / total) * 100}%` }} />
      <span className="bg-state-failed" style={{ width: `${(props.removed / total) * 100}%` }} />
    </span>
  );
}
