import { counted, DEFAULT_APPEARANCE } from '@mesa/core/browser';
import type { ReactNode } from 'react';
import { ListPane } from '@/components/layout/ListPane';
import { Muted } from '@/components/text/Muted';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import { diffFiles } from '../diff/diffFiles';
import { DiffFileList } from '../diff/fileList/DiffFileList';
import { DiffViewMenu } from '../diff/look/DiffViewMenu';
import { useDiffLook } from '../diff/look/useDiffLook';
import { DiffStack, type OpenFile } from '../diff/stack/DiffStack';
import { DiffSteps } from '../diff/stack/DiffSteps';
import { TreeToggle } from '../diff/stack/ListToggles';
import { useDiffStack } from '../diff/stack/useDiffStack';

/** Everything a checkout has that `base` had not when it left it, committed or not, as one diff. */
export function GitCompared(props: {
  target: { project: string; checkout?: string };
  base: string;
  /** The start of its bar. */
  bar: ReactNode;
  onOpenFile?: OpenFile;
}) {
  const { target, base } = props;
  const { look, change } = useDiffLook();
  const { ignoreSpace } = look;
  const read = { ...target, base, untracked: true, ignoreSpace };
  const diff = useCommand('git.diff', { ...read, full: !look.collapse });
  const appearance = useCommand('config.get').data?.appearance ?? DEFAULT_APPEARANCE;
  const run = useRun();
  const stack = useDiffStack(
    diffFiles(diff.data?.rows ?? []),
    `checkout:${target.project}:${target.checkout ?? ''}:${base}`,
  );
  const { files } = stack;
  const omitted = diff.data?.omitted ?? 0;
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
        <ListPane label="Git changes" ownScroll className="bg-card">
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
          ref={stack.room}
          className="flex min-w-0 flex-1 flex-col bg-background"
          aria-label="Git diff"
        >
          {files.length ? (
            <DiffStack
              stack={stack}
              look={look}
              layout="side-by-side"
              fontSize={appearance.diffFontSize}
              onOpenFile={props.onOpenFile}
              readWhole={async ({ path }) =>
                (await run('git.diff', { ...read, path, full: true }))?.rows
              }
              imageOf={() => ({ ...target, before: diff.data?.mergeBase ?? base })}
            >
              {omitted > 0 && (
                <p className="px-3 py-3 text-xs text-state-waiting">
                  {counted(omitted, 'more new file')} not shown
                </p>
              )}
            </DiffStack>
          ) : (
            <Muted className="grid flex-1 place-items-center">
              {diff.data
                ? `No changes since ${base}.`
                : diff.error
                  ? `Could not compare with ${base}: ${diff.error.message}`
                  : 'Reading changes...'}
            </Muted>
          )}
        </section>
      </div>
    </>
  );
}
