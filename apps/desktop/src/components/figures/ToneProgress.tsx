import type { ComponentProps } from 'react';
import { Progress } from '@/components/ui/progress';
import { cn } from '@/lib/utils';

/** How near its end what a bar measures is: uncoloured, amber, then red. */
export type Tone = 'normal' | 'amber' | 'red';

const INDICATOR: Record<Tone, string> = {
  normal: '',
  amber: '[&>[data-slot=progress-indicator]]:bg-state-waiting',
  red: '[&>[data-slot=progress-indicator]]:bg-state-failed',
};

/** A progress bar coloured by its tone, so every context and plan limit bar reads alike. */
export function ToneProgress({
  tone,
  className,
  ...props
}: ComponentProps<typeof Progress> & { tone: Tone }) {
  return <Progress className={cn(className, INDICATOR[tone])} {...props} />;
}
