import type { GitChange } from '@mesa/core';
import { parseFileTarget } from '@mesa/core/browser';
import {
  type KeyboardEvent,
  type MouseEvent,
  type RefObject,
  type SyntheticEvent,
  useRef,
  useState,
} from 'react';
import { useShowGit } from '@/features/git/blame/useShowGit';
import { moveListFocus } from '../browse/listKeys';
import { externalName } from '../editor/externalEditor';
import { useEditorSettings } from '../editor/useEditorSettings';
import { type OpenWay, wayOf } from '../useOpenFile';
import type { RowAction } from './FileRowMenu';
import { parentOf, type TreeRow } from './treeRows';
import { useFileActions } from './useFileActions';
import { useFileDrops } from './useFileDrops';
import { useFileTree } from './useFileTree';

/** What a dialog asks before the tree acts. */
export type Asking =
  | { kind: 'create'; folder: boolean; inside: string }
  | { kind: 'delete'; row: TreeRow }
  | { kind: 'discard'; change: GitChange };

export type FileTreeProps = {
  project: string;
  checkout: string;
  /** Raised after a write from elsewhere, so the tree reads again. */
  revision: number;
  /** The file open beside it, and whether it has changes not saved. */
  opened?: { path: string; dirty: boolean };
  onOpen: (target: { path: string; line?: number }, way?: OpenWay) => void;
  /** Shows an HTML file as its page; not offered without it. */
  onPreview?: (path: string) => void;
  /** A file opens beside a session, not on a page of its own. */
  beside?: boolean;
  /** A file or folder has another path now, or is gone (null). */
  onMoved: (path: string, to: string | null) => void;
  /** The open file is again as the last commit has it. */
  onRestored: () => void;
  /** Searches the contents, of one folder or for a text; not offered without it. */
  onSearch?: (asked: { query?: string; folder?: string }) => void;
  inputRef: RefObject<HTMLInputElement | null>;
  /** The profile's file tree text size in px. */
  fontSize: number;
};

/**
 * The tree with the row the person is on: which has the focus, the menu, the name field or a dialog,
 * and what a key, a menu item, a drop or the filter's Enter does.
 */
export function useTreeCommands(props: FileTreeProps) {
  const { project, checkout, opened } = props;
  const tree = useFileTree({ project, checkout, revision: props.revision });
  const actions = useFileActions({
    project,
    checkout,
    refresh: tree.refresh,
    onMoved: props.onMoved,
  });
  const { rows } = tree;
  const showGit = useShowGit(project);
  const { external } = useEditorSettings().settings;
  const box = useRef<HTMLDivElement>(null);
  const [active, setActive] = useState<string>();
  const [menuPath, setMenuPath] = useState<string>();
  const [renaming, setRenaming] = useState<string>();
  // What the menu asked for that takes the keyboard, once it has closed.
  const next = useRef<RowAction>(undefined);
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
  const open = (row: TreeRow, way?: OpenWay) => {
    if (row.entry.kind === 'directory') tree.toggle(row);
    else if (row.entry.status !== 'deleted') props.onOpen({ path: row.path }, way);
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
    if (action === 'open-mesa') open(row, { in: 'mesa' });
    if (action === 'open-external') open(row, { in: 'external' });
    if (action === 'preview') props.onPreview?.(path);
    if (action === 'stage' || action === 'unstage') void actions.index(action, path);
    if (action === 'discard' && entry.change) setAsking({ kind: 'discard', change: entry.change });
    if (action === 'rename') setRenaming(path);
    if (action === 'delete') setAsking({ kind: 'delete', row });
    if (action === 'copy') void actions.copy(path);
    if (action === 'copy-path') void actions.copyText(`${tree.root}/${path}`, 'the path');
    if (action === 'copy-relative') void actions.copyText(path, 'the relative path');
    if (action === 'history') showGit?.({ checkout: checkout || undefined, path });
    if (action === 'reveal') void actions.reveal(path);
    if (action === 'find')
      props.onSearch?.({ folder: entry.kind === 'directory' ? path : parentOf(path) });
  };
  const rowOf = (event: SyntheticEvent) => {
    const button = (event.target as Element).closest<HTMLElement>('button[data-file-row]');
    return { button, row: rowAt(button?.dataset.fileRow) };
  };
  const onKeyDown = (event: KeyboardEvent) => {
    const { button, row } = rowOf(event);
    if (!button || !row) return;
    const folder = row.entry.kind === 'directory';
    const changeable = row.entry.status !== 'deleted' && !unsaved(row.path) && !actions.acting;
    if (event.key === 'F2' && changeable) act('rename', row);
    // A Mac's delete key is Backspace.
    else if (['Delete', 'Backspace'].includes(event.key) && changeable) act('delete', row);
    else if (event.key === 'ArrowRight' && folder && !row.open) tree.toggle(row);
    else if (event.key === 'ArrowLeft' && folder && row.open) tree.toggle(row);
    else if (event.key === 'ArrowLeft') {
      // The folder it is in: the nearest row above that is less deep.
      const before = rows.slice(0, rows.indexOf(row)).filter((each) => each.depth < row.depth);
      const above = before.at(-1);
      if (above) element(above.path)?.focus();
    } else {
      moveListFocus(event, button);
      return;
    }
    event.preventDefault();
  };
  const tabStop = (rowAt(active) ?? rowAt(opened?.path) ?? rows[0])?.path;
  /** The tree shows `to` where `from` was. */
  const rename = (row: TreeRow, name: string) => {
    const inside = parentOf(row.path);
    const to = inside ? `${inside}/${name}` : name;
    void actions.rename(row.path, to, () => {
      setRenaming(undefined);
      tree.moved(row.path, to);
      // Someone who went on typing in the open file keeps the focus there.
      if (box.current?.contains(document.activeElement)) seek(to);
      else tree.openTo(to);
    });
  };
  return {
    tree,
    box,
    acting: actions.acting,
    tabStop,
    /** One of each for all the rows, which then draw again only when what they show changes. */
    list: {
      onClick: (event: MouseEvent) => {
        const { button, row } = rowOf(event);
        if (!button || !row) return;
        // WebKit leaves a clicked button without the focus, and the row's keys need it.
        button.focus();
        open(row, wayOf(event));
      },
      onFocus: (event: SyntheticEvent) => {
        const { row } = rowOf(event);
        if (row) setActive(row.path);
      },
      onKeyDown,
    },
    act,
    go,
    onReveal: opened && (() => seek(opened.path)),
    /** The ref of the row being sought, which brings it into view. */
    landing: (row: TreeRow) => (row.path === seeking ? land : undefined),
    renaming: {
      path: renaming,
      rename,
      cancel: (row: TreeRow) => {
        setRenaming(undefined);
        setSeeking(row.path);
      },
    },
    menu: {
      row: rowAt(menuPath),
      unsaved: menuPath !== undefined && unsaved(menuPath),
      editor: externalName(external),
      history: showGit && { project, checkout: checkout || undefined },
      openOn: setMenuPath,
      onAction: (action: RowAction) => {
        // The open menu keeps the focus, which the name's field and Search's need.
        if (action === 'rename' || action === 'find') next.current = action;
        else act(action, rowAt(menuPath));
      },
      onClosed: () => {
        if (next.current) act(next.current, rowAt(menuPath));
        else if (menuPath && !asking) element(menuPath)?.focus();
        next.current = undefined;
      },
    },
    dialog: {
      asking,
      cancel: () => setAsking(undefined),
      create: (path: string, folder: boolean) =>
        void actions.create(path, folder, () => {
          setAsking(undefined);
          seek(path);
          if (!folder) props.onOpen({ path });
        }),
      remove: (path: string) => void actions.remove(path, () => setAsking(undefined)),
      discarded: async ({ path, index, oldPath }: GitChange) => {
        // A file the last commit does not have is gone; another is read again as it was.
        if (index === '?' || index === 'A' || oldPath) props.onMoved(path, null);
        else if (opened?.path === path) props.onRestored();
        setAsking(undefined);
        await tree.refresh();
      },
    },
  };
}
export type TreeCommands = ReturnType<typeof useTreeCommands>;
