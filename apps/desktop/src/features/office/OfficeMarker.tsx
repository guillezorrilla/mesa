import { contextPercent, sessionTitle } from '@mesa/core/browser';
import { Crown } from 'lucide-react';
import { memo } from 'react';
import { PixelSprite } from '@/components/figures/PixelSprite';
import { ToneProgress } from '@/components/figures/ToneProgress';
import { contextTone } from '@/features/sessions/state/ContextBar';
import { stateTone } from '@/features/sessions/state/stateTone';
import { cn } from '@/lib/utils';
import { FRAME, look } from './art/characterArt';
import { EMOTES } from './art/sprites';
import type { Member } from './people/officeMembers';
import { type Cell, TILE } from './plan/officePlan';

/**
 * Where a marker sits for a character whose tile's corner is at (`x`, `y`), at `zoom` screen pixels
 * to an art pixel: over its whole frame.
 */
export const place = (x: number, y: number, zoom: number) =>
  `translate(${Math.round(x) * zoom}px, ${(Math.round(y) + TILE - FRAME.h) * zoom}px)`;

/**
 * The button over one character: its bubble, and a nameplate with its unread dot, its family's
 * colour and crown, its subagent count, where it came from or reports to, and its context bar.
 * It starts `at` a tile; the canvas then moves it with its character (`register`).
 */
export const OfficeMarker = memo(function OfficeMarker(props: {
  member: Member;
  at: Cell;
  zoom: number;
  register: (key: string, element: HTMLElement | null) => void;
  onOpen: (id: string) => void;
  onPeek: (id: string | undefined) => void;
}) {
  const { member, at, zoom, register, onOpen, onPeek } = props;
  const { row, pose, visitor } = member;
  const tone = stateTone(pose.state);
  const title = sessionTitle(row);
  const subagents = row.managed && !visitor ? (row.subagents ?? []) : [];
  const context = row.managed && !visitor ? row.context : undefined;
  return (
    <button
      ref={(element) => register(member.key, element)}
      type="button"
      data-testid={visitor ? 'office-visitor' : 'office-agent'}
      data-session={row.id}
      data-state={pose.state}
      data-emote={pose.emote}
      aria-label={`Open session ${title}: ${pose.says}${visitor ? `, visiting from ${visitor}` : ''}`}
      className="absolute top-0 left-0 rounded-sm outline-none hover:z-10 focus-visible:z-10 focus-visible:ring-2 focus-visible:ring-ring"
      style={{
        width: FRAME.w * zoom,
        height: FRAME.h * zoom,
        transform: place(at.col * TILE, at.row * TILE, zoom),
      }}
      onClick={() => onOpen(row.id)}
      onMouseEnter={() => onPeek(row.id)}
      onMouseLeave={() => onPeek(undefined)}
      onFocus={() => onPeek(row.id)}
      onBlur={() => onPeek(undefined)}
    >
      <span
        className={cn(
          'office-bubble office-emote absolute top-2 left-full -ml-1.5 flex size-[18px] items-center justify-center border-2 border-current bg-card',
          tone.ink,
          visitor && 'opacity-60',
        )}
      >
        <PixelSprite map={EMOTES[pose.emote]} palette={{ x: 'currentColor' }} scale={2} />
      </span>
      <span className="absolute top-full left-1/2 flex w-[5.5rem] -translate-x-1/2 flex-col items-center gap-px">
        <span
          className="flex max-w-full items-center gap-1 rounded-sm bg-black/70 px-1 text-[10px] text-white leading-4"
          style={
            member.lead || member.child
              ? { boxShadow: `inset 3px 0 0 ${look(row.id, member.family).shirt}`, paddingLeft: 7 }
              : undefined
          }
        >
          {row.managed && row.unread && (
            <span
              role="img"
              aria-label="Unread"
              className="size-1.5 shrink-0 rounded-full bg-state-unread"
            />
          )}
          {member.lead && (
            <Crown aria-label="Parent" className="size-2.5 shrink-0 text-yellow-300" />
          )}
          <span className="truncate">
            {member.child && '↳ '}
            {title}
          </span>
          {subagents.length > 0 && (
            <span
              data-testid="office-subagents"
              title={`${subagents.length} subagent${subagents.length === 1 ? '' : 's'}: ${subagents.map((s) => s.type ?? 'agent').join(', ')}`}
              className="shrink-0 text-white/70"
            >
              +{subagents.length}
            </span>
          )}
        </span>
        {(visitor || member.reportsTo) && (
          <span className="max-w-full truncate rounded-sm bg-black/50 px-1 text-[9px] text-white/80 leading-3">
            {visitor ? `from ${visitor}` : `↳ ${member.reportsTo}`}
          </span>
        )}
        {context && (
          <ToneProgress
            tone={contextTone(context.used)}
            value={contextPercent(context.used)}
            aria-label={`Context used: ${contextPercent(context.used)}%`}
            className="h-0.5 w-8 bg-black/60"
          />
        )}
      </span>
    </button>
  );
});
