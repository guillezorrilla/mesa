import type { SetupStep } from '@mesa/core';
import { Button } from '@/components/ui/button';
import type { Look } from './useSetup';

/** Leaves a step out, or takes one that was left out in again. */
export function SkipButton(props: { step: SetupStep; disabled: boolean; onLook: Look }) {
  const { id, title, state, canSkip } = props.step;
  if (!canSkip || state === 'done') return null;
  const skipped = state === 'skipped';
  return (
    <Button
      size="xs"
      variant="ghost"
      disabled={props.disabled}
      aria-label={`${skipped ? 'Do' : 'Skip'} ${title}`}
      onClick={() => void props.onLook(skipped ? { unskip: id } : { skip: id })}
    >
      {skipped ? 'Skipped. Do it' : 'Skip'}
    </Button>
  );
}
