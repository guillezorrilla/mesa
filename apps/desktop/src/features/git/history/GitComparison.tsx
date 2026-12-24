import { counted } from '@mesa/core/browser';
import type { ReactNode } from 'react';
import { Stat } from '@/components/figures/Stat';
import { Muted } from '@/components/text/Muted';
import type { DiffLook } from '../diff/look/diffLook';
import { DiffStack, type OpenFile } from '../diff/stack/DiffStack';
import { DiffSteps } from '../diff/stack/DiffSteps';
import { ListToggle } from '../diff/stack/ListToggles';
import { StackFileList } from '../diff/stack/StackFileList';
import { useGitComparison } from './useGitComparison';

/** What one commit changed, or what lies between two refs, as one diff under `title`. */
export function GitComparison(props: {
  target: { project: string; checkout?: string };
  base: string;
  head: string;
  /** Only these files. */
  paths?: string[];
  look: DiffLook;
  title: ReactNode;
  /** Shows how far the two refs are apart. */
  apart?: boolean;
  onOpenFile?: OpenFile;
}) {
  const { look } = props;
  const compared = useGitComparison(props.target, props, look);
  const { data, stack } = compared;
  const { files, room } = stack;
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
          {data && <Stat added={compared.added} removed={compared.removed} />}
          <span className="ml-auto" />
          <DiffSteps stack={stack} />
          <ListToggle stack={stack} />
        </div>
      </header>
      <div ref={room} className="relative flex min-h-0 min-w-0 flex-1">
        {files.length ? (
          <>
            <StackFileList stack={stack} onOpenFile={props.onOpenFile} />
            <DiffStack
              stack={stack}
              look={look}
              layout="side-by-side"
              onOpenFile={props.onOpenFile}
              readWhole={compared.readWhole}
              imageOf={compared.imageOf}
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
