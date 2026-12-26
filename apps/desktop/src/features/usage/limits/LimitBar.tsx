import { limitTone } from '@mesa/core/browser';
import type { ComponentProps } from 'react';
import { ToneProgress } from '@/components/figures/ToneProgress';
import { type PercentShown, shownValue } from './percentShown';

/** A plan limit's bar: filled by what is used or left, toned by what is used (limitTone). */
export function LimitBar({
  percent,
  shown = 'used',
  ...props
}: Omit<ComponentProps<typeof ToneProgress>, 'tone' | 'value'> & {
  percent: number;
  shown?: PercentShown;
}) {
  return <ToneProgress tone={limitTone(percent)} value={shownValue(percent, shown)} {...props} />;
}
