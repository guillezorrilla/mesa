import { type KeyboardEvent, useRef } from 'react';
import type { DiffFile } from '../diffFiles';
import { DiffFileRow } from './DiffFileRow';
import type { DiffTreeNode } from './diffTree';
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
      withFolder={indent === undefined}
      indent={indent}
      notes={notesOn?.(file.path)}
      onShow={onShow}
    />
  );
  return (
    <ul
      ref={list}
      aria-label="Changed files"
      className="min-h-0 flex-1 overflow-y-auto py-1 text-sm"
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
        <PathTree tree={tree} current={current?.path} renderFile={row} />
      ) : (
        files.map((file) => <li key={file.key}>{row(file)}</li>)
      )}
    </ul>
  );
}
