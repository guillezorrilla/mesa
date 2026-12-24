import type { GitChange } from '@mesa/core';
import { FIXED_SHORTCUTS, parseFileTarget } from '@mesa/core/browser';
import { type KeyboardEvent, type RefObject, useRef, useState } from 'react';
import { ReadingBar } from '@/components/status/ReadingBar';
import { RetryAlert } from '@/components/status/RetryAlert';
import { Muted } from '@/components/text/Muted';
import { ContextMenu, ContextMenuTrigger } from '@/components/ui/context-menu';
import { GitDiscardDialog } from '@/features/git/changes/GitDiscardDialog';
import { pressed } from '@/lib/keyboard/shortcutKeys';
import { moveListFocus } from '../browse/listKeys';
import { CreateFileDialog } from '../dialogs/CreateFileDialog';
import { DeleteFileDialog } from '../dialogs/DeleteFileDialog';
import { FileRow } from './FileRow';
import { FileRowMenu, type RowAction } from './FileRowMenu';
import { FileTreeBar } from './FileTreeBar';
import { RenameField } from './RenameField';
import { parentOf, type TreeRow } from './treeRows';
import { useFileActions } from './useFileActions';
import { useFileDrops } from './useFileDrops';
import { useFileTree } from './useFileTree';

type Asking =
  | { kind: 'create'; folder: boolean; inside: string }
  | { kind: 'delete'; row: TreeRow }
  | { kind: 'discard'; change: GitChange };

/**
 * The checkout's files as a tree with their git status, which follows the disk. A right-click or a
 * key acts on a row, files dropped from Finder are copied in, and typing in the field filters by
 * name.
 */
export function FileTree(props: {
  project: string;
  checkout: string;
  /** Raised after a write from elsewhere, so the tree reads again. */
  revision: number;
  /** The file open beside it, and whether it has changes not saved. */
  opened?: { path: string; dirty: boolean };
  onOpen: (target: { path: string; line?: number }) => void;
  /** A file or folder has another path now, or is gone (null). */
  onMoved: (path: string, to: string | null) => void;
  /** Searches the contents, of one folder or for a text. */
  onSearch: (asked: { query?: string; folder?: string }) => void;
  inputRef: RefObject<HTMLInputElement | null>;
  /** The profile's file tree text size in px. */
  fontSize: number;
}) {
  const { project, checkout, opened } = props;
  const tree = useFileTree({ project, checkout, revision: props.revision });
  const actions = useFileActions({
    project,
    checkout,
    refresh: tree.refresh,
    onMoved: props.onMoved,
  });
  const { rows } = tree;
  const box = useRef<HTMLDivElement>(null);
  const [active, setActive] = useState<string>();
  const [menuPath, setMenuPath] = useState<string>();
  const [renaming, setRenaming] = useState<string>();
  const renameNext = useRef<string>(undefined);
  const [asking, setAsking] = useState<Asking>();
  // The row to bring into view and focus once the tree shows it.
  const [seeking, setSeeking] = useState<string>();
  useFileDrops(box, (folder, paths) => void actions.copyIn(folder, paths));

  const rowAt = (path?: string) => rows.find((row) => row.path === path);
  const element = (path: string) =>
    box.current?.querySelector<HTMLElement>(`[data-file-row="${CSS.escape(path)}"]`);
  const land = (row: HTMLElement | null) => {
    if (!row) return;
    row.scrollIntoView({ block: 'nearest' });
    row.focus({ preventScroll: true });
    setSeeking(undefined);
  };
  const seek = (path: string) => {
    tree.openTo(path);
    setSeeking(path);
  };

  const unsaved = (path: string) =>
    Boolean(opened?.dirty && (opened.path === path || opened.path.startsWith(`${path}/`)));
  const open = (row: TreeRow) => {
    if (row.entry.kind === 'directory') tree.toggle(row);
    else if (row.entry.status !== 'deleted') props.onOpen({ path: row.path });
  };
  const go = async () => {
    const target = parseFileTarget(tree.filter);
    const first = tree.filter.trim() && !tree.filter.includes(':') ? await tree.first() : undefined;
    if (first) props.onOpen({ path: first.path });
    else if (target) props.onOpen(target);
  };
  const act = (action: RowAction, row?: TreeRow) => {
    if (action === 'new-file' || action === 'new-folder') {
      const inside = !row ? '' : row.entry.kind === 'directory' ? row.path : parentOf(row.path);
      setAsking({ kind: 'create', folder: action === 'new-folder', inside });
    }
    if (!row) return;
    const { path, entry } = row;
    if (action === 'stage' || action === 'unstage') void actions.index(action, path);
    if (action === 'discard' && entry.change) setAsking({ kind: 'discard', change: entry.change });
    if (action === 'rename') setRenaming(path);
    if (action === 'delete') setAsking({ kind: 'delete', row });
    if (action === 'copy') void actions.copy(path);
    if (action === 'copy-path') void actions.copyText(`${tree.root}/${path}`, 'the path');
    if (action === 'copy-relative') void actions.copyText(path, 'the relative path');
    if (action === 'reveal') void actions.reveal(path);
    if (action === 'find') props.onSearch({ folder: path });
  };
  const onKey = (event: KeyboardEvent<HTMLButtonElement>, row: TreeRow) => {
    const folder = row.entry.kind === 'directory';
    const changeable = row.entry.status !== 'deleted' && !unsaved(row.path) && !actions.acting;
    if (event.key === 'F2' && changeable) act('rename', row);
    else if ((event.key === 'Delete' || pressed(event, 'Mod+Backspace')) && changeable)
      act('delete', row);
    else if (event.key === 'ArrowRight' && folder && !row.open) tree.toggle(row);
    else if (event.key === 'ArrowLeft' && folder && row.open) tree.toggle(row);
    else if (event.key === 'ArrowLeft') {
      // The folder it is in: the nearest row above that is less deep.
      const before = rows.slice(0, rows.indexOf(row)).filter((each) => each.depth < row.depth);
      const above = before.at(-1);
      if (above) element(above.path)?.focus();
    } else {
      moveListFocus(event);
      return;
    }
    event.preventDefault();
  };
  const tabStop = (rowAt(active) ?? rowAt(opened?.path) ?? rows[0])?.path;
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: Cmd+F from anywhere in the pane.
    <div
      className="flex min-h-0 flex-1 flex-col"
      onKeyDown={(event) => {
        if (!pressed(event, FIXED_SHORTCUTS.filterFiles)) return;
        event.preventDefault();
        props.inputRef.current?.select();
      }}
    >
      <FileTreeBar
        tree={tree}
        inputRef={props.inputRef}
        busy={actions.acting}
        onReveal={opened && (() => seek(opened.path))}
        onCreate={() => act('new-file')}
        onGo={() => void go()}
        onSearch={() => props.onSearch({ query: tree.filter.trim() })}
      />
      <ContextMenu>
        <ContextMenuTrigger asChild>
          <div
            ref={box}
            role="tree"
            aria-label="File tree"
            className="min-h-0 flex-1 overflow-auto px-1 pb-2"
            style={{ fontSize: props.fontSize }}
            onContextMenu={(event) =>
              setMenuPath(
                (event.target as Element).closest<HTMLElement>('[data-file-row]')?.dataset.fileRow,
              )
            }
          >
            {tree.reading && <ReadingBar label="Reading the files" />}
            {rows.map((row) =>
              row.path === renaming ? (
                <RenameField
                  key={row.path}
                  row={row}
                  busy={actions.acting}
                  onRename={(name) => {
                    const inside = parentOf(row.path);
                    const to = inside ? `${inside}/${name}` : name;
                    void actions.rename(row.path, to, () => {
                      setRenaming(undefined);
                      tree.moved(row.path, to);
                      seek(to);
                    });
                  }}
                  onCancel={() => {
                    setRenaming(undefined);
                    setSeeking(row.path);
                  }}
                />
              ) : (
                <FileRow
                  key={row.path}
                  ref={row.path === seeking ? land : undefined}
                  row={row}
                  selected={opened?.path === row.path}
                  tabStop={tabStop === row.path}
                  onOpen={() => open(row)}
                  onFocus={() => setActive(row.path)}
                  onKeyDown={(event) => onKey(event, row)}
                />
              ),
            )}
            {tree.truncated && (
              <Muted size="xs" className="p-2">
                The first 200 files. Type more to narrow them.
              </Muted>
            )}
            {!rows.length && tree.error && (
              <RetryAlert
                title="The files could not be read"
                message={tree.error.message}
                onRetry={() => void tree.refresh()}
              />
            )}
            {!rows.length && !tree.error && !tree.reading && (
              <Muted size="xs" className="p-2">
                {tree.filter ? 'No file has that in its name.' : 'No files here yet.'}
              </Muted>
            )}
          </div>
        </ContextMenuTrigger>
        <FileRowMenu
          row={rowAt(menuPath)}
          unsaved={menuPath !== undefined && unsaved(menuPath)}
          busy={actions.acting}
          onAction={(action) => {
            // The open menu keeps the focus, which the name's field needs.
            if (action === 'rename') renameNext.current = menuPath;
            else act(action, rowAt(menuPath));
          }}
          onClosed={() => {
            if (renameNext.current) setRenaming(renameNext.current);
            else if (menuPath && !asking) element(menuPath)?.focus();
            renameNext.current = undefined;
          }}
        />
      </ContextMenu>
      {asking?.kind === 'create' && (
        <CreateFileDialog
          folder={asking.folder}
          inside={asking.inside}
          busy={actions.acting}
          onCreate={(path) =>
            void actions.create(path, asking.folder, () => {
              setAsking(undefined);
              seek(path);
              if (!asking.folder) props.onOpen({ path });
            })
          }
          onCancel={() => setAsking(undefined)}
        />
      )}
      {asking?.kind === 'delete' && (
        <DeleteFileDialog
          path={asking.row.path}
          folder={asking.row.entry.kind === 'directory'}
          busy={actions.acting}
          onDelete={() => void actions.remove(asking.row.path, () => setAsking(undefined))}
          onCancel={() => setAsking(undefined)}
        />
      )}
      {asking?.kind === 'discard' && (
        <GitDiscardDialog
          project={project}
          checkout={checkout || undefined}
          request={{ changes: [asking.change], all: false }}
          onDone={async () => {
            const { path, index, oldPath } = asking.change;
            // A file the last commit does not have is gone; another is read again as it was.
            props.onMoved(path, index === '?' || index === 'A' || oldPath ? null : path);
            setAsking(undefined);
            await tree.refresh();
          }}
          onCancel={() => setAsking(undefined)}
        />
      )}
    </div>
  );
}
