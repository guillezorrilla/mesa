import { counted } from '@mesa/core/browser';
import { CircleCheck } from 'lucide-react';
import type { ReactNode } from 'react';
import { ListPane } from '@/components/layout/ListPane';
import { CenteredState } from '@/components/status/CenteredState';
import { RetryState } from '@/components/status/RetryState';
import { WorkingState } from '@/components/status/WorkingState';
import { DiffFileList } from '../diff/fileList/DiffFileList';
import { DiffViewMenu } from '../diff/look/DiffViewMenu';
import { useDiffLook } from '../diff/look/useDiffLook';
import { DiffStack, type OpenFile } from '../diff/stack/DiffStack';
import { DiffSteps } from '../diff/stack/DiffSteps';
import { TreeToggle } from '../diff/stack/ListToggles';
import { useGitCompared } from './useGitCompared';

/** Everything a checkout has that `base` had not when it left it, committed or not, as one diff. */
export function GitCompared(props: {
  target: { project: string; checkout?: string };
  base: string;
  /** The start of its bar. */
  bar: ReactNode;
  onOpenFile?: OpenFile;
}) {
  const { base } = props;
  const { look, change } = useDiffLook();
  const compared = useGitCompared(props.target, base, look);
  const { diff, stack, omitted } = compared;
  const { files, room } = stack;
  return (
    <>
      <div className="flex shrink-0 flex-wrap items-center gap-x-3 gap-y-1 border-b px-3 py-2">
        {props.bar}
        <span className="ml-auto flex items-center gap-1">
          <DiffSteps stack={stack} />
          <DiffViewMenu
            look={look}
            layout="side-by-side"
            onChange={change}
            onRefresh={() => void diff.refresh()}
          />
        </span>
      </div>
      {/* biome-ignore lint/a11y/noStaticElementInteractions: its keys walk the diff from any control inside. */}
      <div className="flex min-h-0 flex-1" onKeyDown={stack.onKeyDown}>
        <ListPane label="Git changes" ownScroll>
          <div className="flex items-center gap-2 border-b py-1 pr-2 pl-3 text-xs text-muted-foreground">
            {counted(files.length, 'file')}
            <span className="ml-auto" />
            <TreeToggle tree={Boolean(stack.tree)} onToggle={stack.toggleTree} />
          </div>
          <DiffFileList
            files={files}
            tree={stack.tree}
            current={stack.current}
            onShow={stack.pick}
            onOpenFile={props.onOpenFile}
          />
        </ListPane>
        <section
          ref={room}
          className="flex min-w-0 flex-1 flex-col bg-background"
          aria-label="Git diff"
        >
          {files.length ? (
            <DiffStack
              stack={stack}
              look={look}
              layout="side-by-side"
              onOpenFile={props.onOpenFile}
              readWhole={compared.readWhole}
              imageOf={compared.imageOf}
            >
              {omitted > 0 && (
                <p className="px-3 py-3 text-xs text-state-waiting">
                  {counted(omitted, 'more new file')} not shown
                </p>
              )}
            </DiffStack>
          ) : (
            <div className="grid flex-1">
              {diff.data ? (
                <CenteredState
                  icon={CircleCheck}
                  title="No changes"
                  message={`Nothing changed since ${base}.`}
                />
              ) : diff.error ? (
                <RetryState
                  title={`Could not compare with ${base}`}
                  message={diff.error.message}
                  onRetry={diff.refresh}
                />
              ) : (
                <WorkingState>Reading the changes</WorkingState>
              )}
            </div>
          )}
        </section>
      </div>
    </>
  );
}
