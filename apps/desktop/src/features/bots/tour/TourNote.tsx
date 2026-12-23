import { X } from 'lucide-react';
import type { ReactNode } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { StepBar } from '@/components/steps/StepBar';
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
        <StepBar at={TOUR_STEPS.indexOf(props.step) + 1} of={TOUR_STEPS.length} />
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
