import { DiffFileList } from '../fileList/DiffFileList';
import { DiffListColumn } from './DiffListColumn';
import type { OpenFile } from './DiffStack';
import { TreeToggle } from './ListToggles';
import type { DiffStackState } from './useDiffStack';

/** The files of a diff stack beside it, or over it when it is narrow; nothing while the list is closed. */
export function StackFileList({
  stack,
  onOpenFile,
}: {
  stack: DiffStackState;
  onOpenFile?: OpenFile;
}) {
  if (!stack.listShown) return null;
  return (
    <DiffListColumn over={stack.narrow}>
      <div className="flex shrink-0 justify-end border-b p-1">
        <TreeToggle tree={Boolean(stack.tree)} onToggle={stack.toggleTree} />
      </div>
      <DiffFileList
        files={stack.files}
        tree={stack.tree}
        current={stack.current}
        onShow={stack.pick}
        onOpenFile={onOpenFile}
      />
    </DiffListColumn>
  );
}
