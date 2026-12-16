import { X } from 'lucide-react';
import type { ReactNode } from 'react';
import { IconButton } from '@/components/IconButton';
import { cn } from '@/lib/utils';
import { TOUR_STEPS, type TourStep } from './useBotsTour';

/** One step of the bots tour, where it happens: how far along it is, what to do, and its buttons. */
export function TourNote(props: {
  step: TourStep;
  title: string;
  children: ReactNode;
  /** The step's buttons. */
  actions?: ReactNode;
  /** Ends the tour; none where closing what it is in does. */
  onEnd?: () => void;
  className?: string;
}) {
  const at = TOUR_STEPS.indexOf(props.step) + 1;
  return (
    <section
      aria-label="Bots tour"
      data-testid="bots-tour"
      className={cn(
        'space-y-3 rounded-lg border border-primary/40 bg-primary/5 p-4',
        props.className,
      )}
    >
      <div className="flex items-center gap-2">
        <span aria-hidden className="flex flex-1 gap-1">
          {TOUR_STEPS.map((step, index) => (
            <span
              key={step}
              className={cn('h-1 w-5 rounded-full', index < at ? 'bg-primary' : 'bg-border')}
            />
          ))}
        </span>
        <span className="text-muted-foreground text-xs tabular-nums">
          Step {at} of {TOUR_STEPS.length}
        </span>
        {props.onEnd && (
          <IconButton label="End the tour" icon={X} size="icon-xs" onClick={props.onEnd} />
        )}
      </div>
      <div aria-live="polite" className="space-y-2 text-sm">
        <h3 className="font-semibold">{props.title}</h3>
        {props.children}
      </div>
      {props.actions && <div className="flex flex-wrap gap-2">{props.actions}</div>}
    </section>
  );
}
