import type { SessionRecord } from '@mesa/core';
import { contextPercent, contextTokens, modelLabel, timeAgo } from '@mesa/core/browser';
import { useEffect, useRef, useState } from 'react';
import { ToneProgress } from '@/components/figures/ToneProgress';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { useNow } from '@/lib/time/useNow';
import { cn } from '@/lib/utils';
import { contextTone } from '../../state/ContextBar';

/** The ring's colour for each context tone: the Board's context bar's. */
const RING = {
  normal: 'var(--state-idle)',
  amber: 'var(--state-waiting)',
  red: 'var(--state-failed)',
};

/**
 * How full the selected session's context is, as a ring beside its name; clicking it opens its
 * context use: percent and tokens, model, effort, and when it was read.
 */
export function ContextRing(props: {
  ref?: React.Ref<HTMLButtonElement>;
  context?: SessionRecord['context'];
  showPercent?: boolean;
}) {
  const now = useNow();
  const { context } = props;
  const shown = context ? contextPercent(context.used) : 0;
  const tone = context ? contextTone(context.used) : 'normal';
  const [display, setDisplay] = useState<'closed' | 'peek' | 'pinned'>('closed');
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);
  const enter = () => {
    clearTimeout(timer.current);
    setDisplay((current) => (current === 'closed' ? 'peek' : current));
  };
  const leave = () => {
    clearTimeout(timer.current);
    timer.current = setTimeout(
      () => setDisplay((current) => (current === 'peek' ? 'closed' : current)),
      160,
    );
  };
  return (
    <Popover
      open={display !== 'closed'}
      onOpenChange={(open) => setDisplay(open ? 'pinned' : 'closed')}
    >
      <PopoverTrigger
        ref={props.ref}
        type="button"
        data-testid="context-ring"
        data-tone={tone}
        aria-label={context ? `Context window: ${shown}%` : 'Context window: unknown'}
        onPointerEnter={(e) => {
          if (e.pointerType === 'mouse') enter();
        }}
        onPointerLeave={leave}
        onClick={(event) => {
          if (display === 'peek') {
            event.preventDefault();
            setDisplay('pinned');
          }
        }}
        className={cn(
          'flex shrink-0 cursor-pointer items-center justify-center gap-1.5 rounded-md text-xs tabular-nums focus-visible:outline-2 focus-visible:outline-ring',
          props.showPercent && 'h-7 px-2 hover:bg-accent hover:text-foreground',
        )}
      >
        <span
          aria-hidden
          className={cn(
            'size-4 rounded-full p-0.5',
            !context && 'border border-muted-foreground/50',
          )}
          style={
            context
              ? { background: `conic-gradient(${RING[tone]} ${shown}%, var(--border) 0)` }
              : undefined
          }
        >
          {context && <span className="block size-full rounded-full bg-card" />}
        </span>
        {props.showPercent && context && `${shown}%`}
      </PopoverTrigger>
      <PopoverContent
        data-testid="context-panel"
        align="start"
        side={props.showPercent ? 'top' : 'bottom'}
        sideOffset={8}
        onOpenAutoFocus={(event) => event.preventDefault()}
        onCloseAutoFocus={(event) => {
          if (display !== 'pinned') event.preventDefault();
        }}
        onPointerEnter={enter}
        onPointerLeave={leave}
        className="w-80 max-w-[calc(100vw-1rem)] rounded-xl text-xs shadow-lg"
      >
        {context ? (
          <div className="grid gap-2">
            <div className="flex items-baseline justify-between">
              <span className="font-medium text-sm">{shown}% used</span>
              <span className="text-muted-foreground tabular-nums">
                ~{contextTokens(context).toLocaleString()} of {context.window.toLocaleString()}{' '}
                tokens
              </span>
            </div>
            <ToneProgress tone={tone} value={shown} aria-label="Context used" className="h-1.5" />
            <dl className="grid grid-cols-[4rem_minmax(0,1fr)] gap-x-2 gap-y-1">
              <dt className="text-muted-foreground">Model</dt>
              <dd className="break-all">{context.model ? modelLabel(context.model) : 'Unknown'}</dd>
              <dt className="text-muted-foreground">Effort</dt>
              <dd>{context.effort ?? 'Unknown'}</dd>
              <dt className="text-muted-foreground">Read</dt>
              <dd>{timeAgo(context.at, now)}</dd>
            </dl>
          </div>
        ) : (
          <p className="text-muted-foreground">
            No context reading yet: one appears after the agent's first reply.
          </p>
        )}
      </PopoverContent>
    </Popover>
  );
}
