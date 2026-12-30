import { Pause, X } from 'lucide-react';
import { type CSSProperties, memo } from 'react';
import { PixelSprite } from '@/components/figures/PixelSprite';
import { cn } from '@/lib/utils';
import type { BotState } from '../botActivity';
import { UnreadDot } from '../unread/UnreadDot';
import { animalHead, animalPalette } from './animalArt';
import { avatarParts, tileColor } from './avatarId';

/** What each state's badge says to a screen reader; an idle bot has none. */
export const BOT_STATE_LABEL: Record<Exclude<BotState, 'idle'>, string> = {
  'needs-you': 'Needs you',
  working: 'Working',
  failed: 'Failed',
  paused: 'Paused',
};

/**
 * A bot's avatar: its animal on its colour's tile, crisp at each size (a whole number of screen
 * pixels to an art pixel, but for 24 on a non-Retina screen), with its state's badge at the bottom right, a shape of its own each:
 * an exclamation mark, an open ring, a cross, two bars. Something unread is a dot at the top right.
 */
export const BotAvatar = memo(function BotAvatar(props: {
  avatar: string;
  /** 16 beside a title, 24 in the folded group, 32 in a row, 48 in a header, 64 in the picker, 96 in Edit bot. */
  size: 16 | 24 | 32 | 48 | 64 | 96;
  state?: BotState;
  unread?: boolean;
}) {
  const { avatar, size, state = 'idle', unread } = props;
  const { animal, tile } = avatarParts(avatar);
  return (
    <span
      data-testid="bot-avatar"
      data-avatar={avatar}
      data-state={state}
      className="relative inline-block shrink-0"
      style={{ width: size, height: size }}
    >
      <span
        className="block size-full overflow-hidden bg-[color-mix(in_oklab,var(--tile)_35%,var(--card))] dark:bg-[color-mix(in_oklab,var(--tile)_60%,var(--card))]"
        style={{ '--tile': tileColor(tile), borderRadius: Math.max(3, size / 8) } as CSSProperties}
      >
        <PixelSprite
          map={animalHead(animal)}
          palette={animalPalette(animal)}
          scale={size / 16}
          // A button and a list item give an svg without a size of its own theirs.
          className="size-full"
        />
      </span>
      {state !== 'idle' && <StateMark state={state} size={size} />}
      {unread && (
        <UnreadDot
          label="Unread"
          className={cn(
            'absolute -top-1 -right-1 ring-2 ring-card',
            size >= 32 ? 'size-2.5' : 'size-2',
          )}
        />
      )}
    </span>
  );
});

function StateMark({ state, size }: { state: Exclude<BotState, 'idle'>; size: number }) {
  const width = size >= 64 ? 20 : size >= 48 ? 16 : size >= 32 ? 14 : 12;
  return (
    <span
      role="img"
      aria-label={BOT_STATE_LABEL[state]}
      title={BOT_STATE_LABEL[state]}
      className={cn(
        'absolute flex items-center justify-center rounded-full font-bold leading-none ring-2 ring-card',
        state === 'needs-you' && 'bg-state-waiting text-background',
        state === 'working' && 'bg-card text-state-working',
        state === 'failed' && 'bg-state-failed text-background',
        state === 'paused' && 'bg-muted-foreground text-background',
      )}
      style={{ width, height: width, right: -width / 4, bottom: -width / 4, fontSize: width - 4 }}
    >
      {state === 'needs-you' && '!'}
      {state === 'working' && (
        <span
          aria-hidden
          className="size-full rounded-full border-2 border-current border-t-transparent motion-safe:animate-spin"
        />
      )}
      {state === 'failed' && <X aria-hidden strokeWidth={4} className="size-[70%]" />}
      {state === 'paused' && <Pause aria-hidden fill="currentColor" className="size-[65%]" />}
    </span>
  );
}
