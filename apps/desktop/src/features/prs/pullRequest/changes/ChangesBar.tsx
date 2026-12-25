import { counted } from '@mesa/core/browser';
import { ChevronDown, ChevronUp, PanelLeft, PanelRight } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { DiffViewMenu } from '@/features/git/diff/look/DiffViewMenu';
import type { useDiffLook } from '@/features/git/diff/look/useDiffLook';
import { DiffSteps } from '@/features/git/diff/stack/DiffSteps';
import type { DiffStackState } from '@/features/git/diff/stack/useDiffStack';
import type { PrThreads } from '../threads/usePrThreads';
import type { ChangesView } from './usePrChanges';

/** Over the diff: which changes it has, how much of it is viewed, the steps through it, its look, and the hidden columns. */
export function ChangesBar(props: {
  view: ChangesView;
  /** Shows the changes since my review, or all; none when there is no choice. */
  onView?: (view: ChangesView) => void;
  stack: DiffStackState;
  threads: Pick<PrThreads, 'shown' | 'index'>;
  /** To the next or previous comment. */
  onStep: (by: 1 | -1) => void;
  look: ReturnType<typeof useDiffLook>;
  /** Bring a hidden column back; none while it shows. */
  onFiles?: () => void;
  onSide?: () => void;
}) {
  const { stack, threads } = props;
  const viewed = stack.files.filter(stack.isViewed).length;
  const comments = counted(threads.shown.length, 'comment');
  return (
    <div className="flex h-10 shrink-0 items-center gap-1 border-b bg-card px-1.5">
      {props.onFiles && <IconButton label="Show files" icon={PanelLeft} onClick={props.onFiles} />}
      {props.onView && (
        <SegmentedControl
          label="Which changes"
          options={[
            ['since', 'Since your review'],
            ['all', 'All changes'],
          ]}
          value={props.view}
          onChange={props.onView}
          className="shrink-0"
        />
      )}
      <span className="min-w-0 truncate px-1.5 text-muted-foreground text-xs tabular-nums">
        {stack.files.length > 0 && `${viewed} of ${counted(stack.files.length, 'file')} viewed`}
      </span>
      <div className="ml-auto flex shrink-0 items-center gap-2">
        {!stack.narrow && <DiffSteps stack={stack} />}
        <div className="flex items-center">
          <span className="mr-1 whitespace-nowrap text-muted-foreground text-xs tabular-nums">
            {threads.index < 0 ? comments : `${threads.index + 1} of ${comments}`}
          </span>
          <IconButton
            label="Previous comment"
            title="Previous comment (P)"
            icon={ChevronUp}
            disabled={!threads.shown.length}
            onClick={() => props.onStep(-1)}
          />
          <IconButton
            label="Next comment"
            title="Next comment (N)"
            icon={ChevronDown}
            disabled={!threads.shown.length}
            onClick={() => props.onStep(1)}
          />
        </div>
        <div className="flex items-center">
          <DiffViewMenu look={props.look.look} layout="inline" onChange={props.look.change} fixed />
          {props.onSide && (
            <IconButton
              label="Show comments and details"
              icon={PanelRight}
              onClick={props.onSide}
            />
          )}
        </div>
      </div>
    </div>
  );
}
