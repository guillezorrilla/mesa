import { counted } from '@mesa/core/browser';
import { useEffect, useEffectEvent } from 'react';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Muted } from '@/components/text/Muted';
import { useCommand } from '@/lib/calls/useCommand';
import { type DiffFile, diffFiles } from '../diff/diffFiles';
import { DiffFileList } from '../diff/fileList/DiffFileList';
import { diffTree } from '../diff/fileList/diffTree';
import type { GitColumnState } from './useGitColumn';

type Props = {
  target: { project: string; checkout?: string };
  branch: GitColumnState['branch'];
  tree: boolean;
  /** Counts the changes to the checkout, which is read again after one. */
  revision: number;
  onOpenFile: (file: DiffFile) => void;
};

/** With nothing left to commit: the files the branch's commits changed. */
export function CommittedFiles(props: Props) {
  const { ahead, baseRef } = props.branch;
  if (!ahead || !baseRef)
    return (
      <Muted className="px-3 pb-3 text-xs">Nothing to commit. The files are as committed.</Muted>
    );
  return <Committed {...props} base={baseRef} />;
}

function Committed({ target, branch, base, tree, revision, onOpenFile }: Props & { base: string }) {
  const diff = useCommand('git.diff', { ...target, base, full: false, ignoreSpace: false });
  const readAgain = useEffectEvent(() => void diff.refresh());
  useEffect(() => {
    if (revision) readAgain();
  }, [revision]);
  const files = diffFiles(diff.data?.rows ?? []);
  return (
    <FoldGroup name="Committed" count={files.length} className="px-3 [&>div:last-child]:-mx-3">
      <Muted className="px-3 text-xs">
        Nothing to commit. {counted(branch.ahead, 'commit')} ahead of {branch.base}.
      </Muted>
      <DiffFileList
        files={files}
        tree={tree ? diffTree(files) : undefined}
        onShow={(key) => {
          const file = files.find((each) => each.key === key);
          if (file) onOpenFile(file);
        }}
        onOpenFile={onOpenFile}
      />
    </FoldGroup>
  );
}
