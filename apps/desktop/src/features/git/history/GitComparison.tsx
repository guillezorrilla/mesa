import { counted, DEFAULT_APPEARANCE } from '@mesa/core/browser';
import type { ReactNode } from 'react';
import { Stat } from '@/components/figures/Stat';
import { Muted } from '@/components/text/Muted';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import { diffFiles } from '../diff/diffFiles';
import { DiffFileList } from '../diff/fileList/DiffFileList';
import type { DiffLook } from '../diff/look/diffLook';
import { DiffListColumn } from '../diff/stack/DiffListColumn';
import { DiffStack } from '../diff/stack/DiffStack';
import { DiffSteps } from '../diff/stack/DiffSteps';
import { ListToggle, TreeToggle } from '../diff/stack/ListToggles';
import { useDiffStack } from '../diff/stack/useDiffStack';

/** What one commit changed, or what lies between two refs, as one diff under `title`. */
export function GitComparison(props: {
  target: { project: string; checkout?: string };
  base: string;
  head: string;
  look: DiffLook;
  title: ReactNode;
  /** Shows how far the two refs are apart. */
  apart?: boolean;
}) {
  const { target, base, head, look } = props;
  const { ignoreSpace } = look;
  const read = { ...target, base, head, ignoreSpace };
  const compared = useCommand('git.compare', { ...read, full: !look.collapse });
  const appearance = useCommand('config.get').data?.appearance ?? DEFAULT_APPEARANCE;
  const run = useRun();
  const { data } = compared;
  const patch = diffFiles(data?.rows ?? []);
  const stack = useDiffStack(patch, `compare:${target.project}:${base}:${head}`, { list: false });
  const { files } = stack;
  const sum = (side: 'added' | 'removed') => files.reduce((all, file) => all + file[side], 0);
  return (
    <section
      aria-label="Git comparison"
      className="flex min-w-0 flex-1 flex-col bg-background"
      onKeyDown={stack.onKeyDown}
    >
      <header className="shrink-0 border-b px-4 pt-3 pb-1.5">
        {props.title}
        <div className="mt-1 flex items-center gap-2 text-xs text-muted-foreground">
          {props.apart && data && (
            <span>
              {data.behind} behind, {data.ahead} ahead
            </span>
          )}
          {data && <span>{counted(files.length, 'file')} changed</span>}
          {data && <Stat added={sum('added')} removed={sum('removed')} />}
          <span className="ml-auto" />
          <DiffSteps stack={stack} />
          <ListToggle stack={stack} />
        </div>
      </header>
      <div ref={stack.room} className="relative flex min-h-0 min-w-0 flex-1">
        {files.length ? (
          <>
            {stack.listShown && (
              <DiffListColumn over={stack.narrow}>
                <div className="flex shrink-0 justify-end border-b p-1">
                  <TreeToggle tree={Boolean(stack.tree)} onToggle={stack.toggleTree} />
                </div>
                <DiffFileList
                  files={files}
                  tree={stack.tree}
                  current={stack.current}
                  onShow={stack.pick}
                />
              </DiffListColumn>
            )}
            <DiffStack
              stack={stack}
              look={look}
              layout="side-by-side"
              fontSize={appearance.diffFontSize}
              readWhole={async ({ path }) =>
                (await run('git.compare', { ...read, path, full: true }))?.rows
              }
              imageOf={() => ({ ...target, before: base, after: head })}
            />
          </>
        ) : (
          <Muted className="grid flex-1 place-items-center px-6 text-center">
            {data
              ? 'No file changes here.'
              : compared.error
                ? `Could not read the changes: ${compared.error.message}`
                : 'Reading changes...'}
          </Muted>
        )}
      </div>
    </section>
  );
}
