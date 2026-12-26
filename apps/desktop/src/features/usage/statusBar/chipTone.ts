import type { Tone } from '@/components/figures/ToneProgress';

/** The colour of a status bar chip's warning mark: amber, then red. */
export const CHIP_MARK: Record<Tone, string> = {
  normal: '',
  amber: 'text-state-waiting',
  red: 'text-destructive',
};
