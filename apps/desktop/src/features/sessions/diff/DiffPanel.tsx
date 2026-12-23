import type { ListedNote } from '@mesa/core';
import { counted, DEFAULT_APPEARANCE, notesPrompt } from '@mesa/core/browser';
import {
  GitBranch,
  MessageSquarePlus,
  NotebookPen,
  RefreshCw,
  SquareArrowOutUpRight,
} from 'lucide-react';
import { memo, useEffect, useMemo, useRef, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { Stat } from '@/components/figures/Stat';
import { useToast } from '@/components/status/Toast';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { DiffViewToggles } from '@/features/git/diff/DiffViewToggles';
import { diffFiles } from '@/features/git/diff/diffFiles';
import { GitDiffFiles } from '@/features/git/diff/GitDiffFiles';
import { useDiffView } from '@/features/git/diff/useDiffView';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import { cn } from '@/lib/utils';
import { GuardrailDialog } from '../dialogs/GuardrailDialog';
import { PanelBody } from '../pane/PanelBody';
import { DiffBasePicker } from './DiffBasePicker';
import { NotesListPanel } from './NotesListPanel';
import { SendNotesMenu } from './SendNotesMenu';
import { useDiffNotes } from './useDiffNotes';
import { useLineNotes } from './useLineNotes';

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
  // The ref picked to compare with; none: the session's own base (sessions.diff).
  const [base, setBase] = useState<string>();
  const changes = useCommand('sessions.diff', { id: props.sessionId, base });
  const data = changes.data;
  // The picked base, else the read's: it stays while a picked base is read, or fails.
  const shownBase = base ?? data?.base;
  const appearance = useCommand('config.get').data?.appearance ?? DEFAULT_APPEARANCE;
  const run = useRun();
  const seenState = useRef<string | undefined>(props.state);
  // biome-ignore lint/correctness/useExhaustiveDependencies: only a new session state reads again.
  useEffect(() => {
    if (seenState.current !== undefined && props.state !== seenState.current) refresh();
    seenState.current = props.state;
  }, [props.state]);
  // Hidden while another session is selected (SidePanels): showing it again reads anew
  // (useCommand), so a state it missed while hidden needs no read of its own.
  useEffect(
    () => () => {
      seenState.current = undefined;
    },
    [],
  );

  // Kept across renders, so a resize drag hands GitDiffRows the same rows and it skips the work.
  const files = useMemo(() => diffFiles(data?.rows ?? []), [data]);
  const view = useDiffView(files);
  const { file } = view;
  const full = Boolean(props.full);
  const [wasFull, setWasFull] = useState(false);
  if (full !== wasFull) {
    setWasFull(full);
    view.setLayout(full ? 'side-by-side' : 'inline');
  }
  const notes = useDiffNotes(props.sessionId);
  const lineNotes = useLineNotes(file?.path, file?.rows ?? [], notes);
  const [showNotes, setShowNotes] = useState(true);
  const [jump, setJump] = useState<ListedNote>();
  const { clipboard } = usePlatform();
  const toast = useToast();
  // A note picked in the list: its file opens, then, once it shows, the diff scrolls to it.
  useEffect(() => {
    if (!jump || file?.path !== jump.path) return;
    document.getElementById(`note-${jump.id}`)?.scrollIntoView({ block: 'center' });
    setJump(undefined);
  }, [jump, file]);
  const jumpTo = (note: ListedNote) => {
    // A note on a file this diff no longer has stays in the list only.
    if (!files.some((f) => f.path === note.path)) return;
    view.open(note.path);
    setJump(note);
  };
  const copyAll = async () => {
    try {
      await clipboard.write(notesPrompt(notes.notes));
      toast(`Copied ${counted(notes.notes.length, 'note')}`, 'confirmation');
    } catch (error) {
      toast(
        `Could not copy the notes: ${error instanceof Error ? error.message : String(error)}`,
        'alert',
      );
    }
  };
  // The notes are read with the diff, so a note whose lines changed shows it.
  const refresh = () => {
    void changes.refresh();
    void notes.refresh();
  };
  // The branch the diff read, as the board's may lag a move; the main checkout keeps its name.
  const label = props.branch ? (data?.branch ?? props.branch) : 'This checkout';
  const added = files.reduce((sum, each) => sum + each.added, 0);
  const removed = files.reduce((sum, each) => sum + each.removed, 0);

  return (
    <PanelBody label="Session changes" onKeyDown={view.walk}>
      <header className="shrink-0 border-b">
        <div className="flex items-center gap-2 px-3 pt-2.5 pb-2">
          <GitBranch aria-hidden className="size-4 shrink-0 text-state-working" />
          <p className="flex min-w-0 items-baseline gap-1.5 text-sm">
            <span className="truncate font-mono font-medium" title={label}>
              {label}
            </span>
            {shownBase && (
              <span className="shrink-0 text-muted-foreground">
                since{' '}
                <DiffBasePicker
                  project={props.project}
                  checkout={props.checkout}
                  base={shownBase}
                  onPick={setBase}
                />
              </span>
            )}
          </p>
          <span className="ml-auto" />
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
            onClick={() => setShowNotes(!showNotes)}
          />
          <IconButton
            label="Refresh changes"
            icon={RefreshCw}
            disabled={changes.busy}
            className={cn(changes.busy && '[&_svg]:animate-spin')}
            onClick={refresh}
          />
          <DiffViewToggles view={view} />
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
          fontSize={appearance.diffFontSize}
          wide={full}
          before={lineNotes.before}
          slots={lineNotes.slots}
          listFooter={
            showNotes && (
              <NotesListPanel
                notes={notes.notes}
                busy={notes.acting}
                nameOf={notes.nameOf}
                onJump={jumpTo}
                onCopy={() => void copyAll()}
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
                <Button
                  variant="ghost"
                  size="xs"
                  onClick={() =>
                    void run('files.open', {
                      project: data.checkout.project,
                      checkout: data.checkout.path,
                      path: file.path,
                      line: file.firstLine,
                    })
                  }
                >
                  <SquareArrowOutUpRight aria-hidden /> Open in editor
                </Button>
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
