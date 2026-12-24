import { counted } from '@mesa/core/browser';
import { use } from 'react';
import { Stat } from '@/components/figures/Stat';
import { Muted } from '@/components/text/Muted';
import { wayOf } from '@/features/files/useOpenFile';
import { DiffFileList } from '@/features/git/diff/fileList/DiffFileList';
import { DiffListColumn } from '@/features/git/diff/stack/DiffListColumn';
import { DiffStack, type OpenFile } from '@/features/git/diff/stack/DiffStack';
import { TreeToggle } from '@/features/git/diff/stack/ListToggles';
import { GuardrailDialog } from '../dialogs/GuardrailDialog';
import { SessionFilesContext } from '../pane/files/sessionFiles';
import { PanelBody } from '../pane/PanelBody';
import { DiffPanelHeader } from './DiffPanelHeader';
import { NotedFile } from './NotedFile';
import { NotesListPanel } from './NotesListPanel';
import { useDiffPanel } from './useDiffPanel';

/**
 * Everything the selected session changed since it left its base branch, as one diff beside the
 * list of its files, with the review notes on it. A new session `state` (it went idle, or started
 * working) reads the changes again.
 */
export function DiffPanel(props: {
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
  const { changes, data, stack, notes } = panel;
  const { files, current } = stack;
  const layout = props.full ? 'side-by-side' : 'inline';
  const openFile: OpenFile = ({ path, status, firstLine: line }, event) => {
    if (status !== 'D') sessionFiles?.open(props.sessionId, { path, line }, wayOf(event));
  };
  return (
    <PanelBody label="Session changes" onKeyDown={stack.onKeyDown}>
      <DiffPanelHeader
        panel={panel}
        project={props.project}
        checkout={props.checkout}
        layout={layout}
      />
      <div ref={stack.room} className="relative flex min-h-0 min-w-0 flex-1">
        {!data ? (
          <Muted className="grid flex-1 place-items-center px-6 text-center">
            {changes.error
              ? `Could not read this session's changes: ${changes.error.message}`
              : 'Reading changes...'}
          </Muted>
        ) : !files.length ? (
          <div className="grid flex-1 place-content-center gap-1 px-6 text-center">
            <p className="text-sm font-medium">No changes since {data.base}</p>
            <Muted size="xs">
              Commits, edits and new files show up here as the session makes them.
            </Muted>
          </div>
        ) : (
          <>
            {stack.listShown && (
              <DiffListColumn wide={props.full} over={stack.narrow}>
                <div className="flex shrink-0 items-center gap-2 border-b py-1 pr-1 pl-3 text-xs text-muted-foreground">
                  <span className="truncate">{counted(data.ahead, 'commit')}</span>
                  <span className="shrink-0">{counted(files.length, 'file')}</span>
                  <Stat added={panel.added} removed={panel.removed} />
                  <span className="ml-auto" />
                  <TreeToggle tree={Boolean(stack.tree)} onToggle={stack.toggleTree} />
                </div>
                <DiffFileList
                  files={files}
                  tree={stack.tree}
                  current={current}
                  notesOn={(path) => notes.notes.filter((note) => note.path === path).length}
                  onShow={stack.pick}
                  onOpenFile={openFile}
                />
                {notes.notes.length > 0 && (
                  <NotesListPanel
                    notes={notes.notes}
                    busy={notes.acting}
                    nameOf={notes.nameOf}
                    onJump={panel.jumpTo}
                    onCopy={() => void panel.copyAll()}
                    onClearSent={() => void notes.clearSent()}
                  />
                )}
              </DiffListColumn>
            )}
            <DiffStack
              stack={stack}
              look={panel.look}
              layout={layout}
              fontSize={panel.fontSize}
              onOpenFile={sessionFiles ? openFile : undefined}
              readWhole={panel.readWhole}
              imageOf={panel.imageOf}
              renderFile={(section) => (
                <NotedFile
                  {...section}
                  notes={notes}
                  onPreview={
                    sessionFiles && ((path) => sessionFiles.preview(props.sessionId, path))
                  }
                />
              )}
            >
              {data.omitted > 0 && (
                <p className="px-3 py-3 text-xs text-state-waiting">
                  {counted(data.omitted, 'more new file')} not shown
                </p>
              )}
            </DiffStack>
          </>
        )}
      </div>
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
}
