import type { Tone } from '@/components/ToneProgress';

/** A status bar chip's warning tint: amber, then red. */
export const CHIP_TINT: Record<Tone, string> = {
  normal: '',
  amber: 'bg-state-waiting/15 ring-1 ring-state-waiting/40',
  red: 'bg-destructive/15 ring-1 ring-destructive/40',
};

/** Its warning mark's colour. */
export const CHIP_MARK: Record<Tone, string> = {
  normal: '',
  amber: 'text-state-waiting',
  red: 'text-destructive',
};
