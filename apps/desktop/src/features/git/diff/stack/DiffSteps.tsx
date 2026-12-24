import { counted } from '@mesa/core/browser';
import { ChevronDown, ChevronUp } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import type { DiffStackState } from './useDiffStack';

/** Previous and next change over all the files, and which one this is. */
export function DiffSteps({ stack }: { stack: DiffStackState }) {
  const { at, changes, step } = stack;
  return (
    <div className="flex items-center">
      <span className="mr-1 text-xs whitespace-nowrap text-muted-foreground tabular-nums">
        {at < 0 ? counted(changes, 'change') : `${at + 1} of ${changes}`}
      </span>
      <IconButton
        label="Previous change"
        title="Previous change (Shift F7)"
        icon={ChevronUp}
        disabled={at === 0 || !changes}
        onClick={() => step(-1)}
      />
      <IconButton
        label="Next change"
        title="Next change (F7)"
        icon={ChevronDown}
        disabled={!changes || at === changes - 1}
        onClick={() => step(1)}
      />
    </div>
  );
}
