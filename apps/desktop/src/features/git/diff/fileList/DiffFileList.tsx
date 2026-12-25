import { counted } from '@mesa/core/browser';
import { type KeyboardEvent, useRef } from 'react';
import type { DiffFile } from '../diffFiles';
import { DiffFileRow } from './DiffFileRow';
import type { DiffTreeNode } from './diffTree';
import { NewMark } from './NewMark';
import { NoteCount } from './NoteCount';
import { PathTree } from './PathTree';
import { treeKeys } from './treeKeys';
import { useShownRow } from './useShownRow';

/** The changed files, in their folders or flat, in one scrolling list that follows the file in view. */
export function DiffFileList(props: {
  files: DiffFile[];
  /** The folder tree to show (diffTree); none for the flat list. */
  tree?: DiffTreeNode<DiffFile>[];
  /** The file in view. */
  current?: DiffFile;
  notesOn?: (path: string) => number;
  /** The paths to mark as new to the person. */
  fresh?: ReadonlySet<string>;
  /** The files are what a search found, so no folder hides one. */
  found?: boolean;
  onShow: (key: string) => void;
  /** Enter on a file. */
  onOpenFile?: (file: DiffFile, event: KeyboardEvent) => void;
}) {
  const { files, tree, current, notesOn, onShow, onOpenFile } = props;
  const list = useRef<HTMLUListElement>(null);
  useShownRow(list, current?.key);
  const row = (file: DiffFile, indent?: number) => (
    <DiffFileRow
      file={file}
      current={file.key === current?.key}
      indent={indent}
      notes={notesOn?.(file.path)}
      isNew={props.fresh?.has(file.path)}
      onShow={onShow}
    />
  );
  const inside = (closed: DiffFile[]) => {
    const notes = closed.reduce((sum, file) => sum + (notesOn?.(file.path) ?? 0), 0);
    return (
      <span className="flex items-center gap-2">
        {closed.some(({ path }) => props.fresh?.has(path)) && <NewMark />}
        {notes > 0 && <NoteCount count={notes} />}
        {counted(closed.length, 'file')}
      </span>
    );
  };
  return (
    <ul
      ref={list}
      aria-label="Changed files"
      className="@container min-h-0 flex-1 overflow-y-auto py-1 text-sm"
      onKeyDown={(event) =>
        treeKeys(
          event,
          onOpenFile &&
            ((key, pressed) => {
              const file = files.find((each) => each.key === key);
              if (file) onOpenFile(file, pressed);
            }),
        )
      }
    >
      {tree ? (
        <PathTree
          tree={tree}
          current={current?.path}
          renderFile={row}
          allOpen={props.found}
          closedNote={inside}
        />
      ) : (
        files.map((file) => <li key={file.key}>{row(file)}</li>)
      )}
    </ul>
  );
}
