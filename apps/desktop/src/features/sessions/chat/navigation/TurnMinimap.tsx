import { useLayoutEffect, useRef, useState } from 'react';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { cn } from '@/lib/utils';
import type { turns } from './history';

type Turn = ReturnType<typeof turns>[number];

// Bound the number of marks without skipping turns when using the arrow keys.
const marks = 45;

export function TurnMinimap({
  turns,
  active,
  jump,
}: {
  turns: Turn[];
  active?: Turn;
  jump: (id: string) => void;
}) {
  const nav = useRef<HTMLElement>(null);
  const [hover, point] = useState<number>();
  const [focus, select] = useState<string>();
  const focused = focus ? turns.findIndex((turn) => turn.id === focus) : -1;
  const cursor = hover ?? (focused < 0 ? undefined : focused);
  const count = Math.min(marks, turns.length);
  const bucket = (index: number) => Math.floor((index * count) / turns.length);
  const current = Math.max(0, active ? turns.indexOf(active) : 0);
  const selected = cursor !== undefined && turns[cursor] ? cursor : current;
  const slot = bucket(focused);
  useLayoutEffect(() => {
    if (slot >= 0 && nav.current?.matches(':focus-within'))
      nav.current.querySelectorAll('button')[slot]?.focus({ preventScroll: true });
  }, [slot]);
  return (
    <nav
      ref={nav}
      aria-label="Turn minimap"
      className="pointer-events-none absolute top-10 right-2 bottom-3 z-10 flex w-4 flex-col justify-center"
      onPointerLeave={() => point(undefined)}
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget)) select(undefined);
      }}
    >
      {Array.from({ length: count }, (_, i) => {
        const start = Math.ceil((i * turns.length) / count);
        const end = Math.ceil(((i + 1) * turns.length) / count) - 1;
        const index =
          slot === i && bucket(selected) !== i
            ? focused
            : bucket(selected) === i
              ? selected
              : bucket(current) === i
                ? current
                : i === count - 1
                  ? end
                  : start;
        const turn = turns[index];
        if (!turn) return null;
        const distance = cursor === undefined ? Infinity : Math.abs(i - bucket(cursor));
        return (
          // biome-ignore lint/suspicious/noArrayIndexKey: a stationary gutter slot keeps focus when history grows.
          <Tooltip key={i}>
            <TooltipTrigger asChild>
              <button
                type="button"
                aria-label={`Turn ${index + 1}: ${turn.text.slice(0, 90)}`}
                aria-current={current === index ? 'step' : undefined}
                tabIndex={bucket(current) === i ? 0 : -1}
                className="pointer-events-auto flex min-h-0 max-h-4 flex-1 items-center justify-end rounded-sm outline-none focus-visible:ring-2 focus-visible:ring-ring"
                onPointerMove={(event) => {
                  const rect = event.currentTarget.getBoundingClientRect();
                  const fraction = (event.clientY - rect.top) / rect.height;
                  point(
                    Math.max(
                      start,
                      Math.min(end, start + Math.floor(fraction * (end - start + 1))),
                    ),
                  );
                }}
                onFocus={() => select(turn.id)}
                onClick={(event) =>
                  jump(
                    (event.detail === 0 && slot === i ? turns[focused]?.id : undefined) ?? turn.id,
                  )
                }
                onKeyDown={(event) => {
                  const next = (
                    {
                      ArrowUp: (slot === i ? focused : index) - 1,
                      ArrowDown: (slot === i ? focused : index) + 1,
                      Home: 0,
                      End: turns.length - 1,
                    } as Record<string, number>
                  )[event.key];
                  if (next === undefined) return;
                  event.preventDefault();
                  if (!turns[next]) return;
                  event.currentTarget
                    .closest('nav')
                    ?.querySelectorAll('button')
                    [bucket(next)]?.focus();
                  point(undefined);
                  select(turns[next].id);
                }}
              >
                <span
                  className={cn(
                    'h-0.5 w-2 max-h-full rounded-full bg-muted-foreground/50 motion-safe:transition-transform origin-right',
                    bucket(current) === i && 'bg-primary scale-x-150',
                    distance === 2 && 'scale-x-150',
                    distance === 1 && 'scale-x-200',
                    distance === 0 && 'scale-x-300 bg-foreground',
                  )}
                />
              </button>
            </TooltipTrigger>
            <TooltipContent side="left" className="max-w-72 break-words">
              <span className="font-medium tabular-nums">
                Turn {index + 1} of {turns.length}
              </span>
              <p className="mt-1 line-clamp-3">{turn.text.slice(0, 300)}</p>
              {turn.reply && (
                <p className="mt-1 line-clamp-2 text-muted-foreground">{turn.reply}</p>
              )}
            </TooltipContent>
          </Tooltip>
        );
      })}
    </nav>
  );
}
