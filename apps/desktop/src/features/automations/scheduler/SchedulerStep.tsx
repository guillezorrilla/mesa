import { CalendarClock, X } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Button } from '@/components/ui/button';
import { PlaceText } from '@/lib/place/PlaceText';
import { cn } from '@/lib/utils';
import type { Scheduler } from './useScheduler';

/** The first thing to do while the scheduler is missing: what needs it, what it adds, Install. */
export function SchedulerStep(props: {
  scheduler: Scheduler;
  onInstalled?: () => void;
  /** Where it is a reminder and not what the screen needs: closes it. */
  onClose?: () => void;
  className?: string;
}) {
  const { scheduler } = props;
  if (!scheduler.missing) return null;
  const stopped = scheduler.data?.installed;
  return (
    <section
      aria-label="Scheduler"
      data-testid="scheduler-step"
      className={cn('rounded-lg border border-ring/40 bg-ring/5 p-3 text-sm', props.className)}
    >
      <h3 className="flex items-center gap-2 font-medium">
        <CalendarClock aria-hidden className="size-4 shrink-0 text-ring" />
        {stopped ? 'Start the scheduler' : 'First, install the scheduler'}
        {props.onClose && (
          <IconButton
            label="Close scheduler reminder"
            icon={X}
            className="-my-1.5 -mr-1.5 ml-auto"
            onClick={props.onClose}
          />
        )}
      </h3>
      <p className="mt-1 text-muted-foreground text-xs leading-relaxed">
        <PlaceText>
          Bots need it to work by themselves: Heartbeat, check-ins, automations, and asks from
          tickets and pull requests. Chat works without it. {stopped ? 'It is' : 'It adds'} one
          small background job on this Mac, which you can remove in Automations
          {stopped && ', and it is not running'}.
        </PlaceText>
      </p>
      <InstallButton
        scheduler={scheduler}
        label={stopped ? 'Start scheduler' : 'Install scheduler'}
        onInstalled={props.onInstalled}
      />
    </section>
  );
}

/** The scheduler in one line, where it is said in full elsewhere: what is missing, and Install. */
export function SchedulerLine(props: { scheduler: Scheduler; onInstalled?: () => void }) {
  const { missing, data, installing, failed, install } = props.scheduler;
  if (!missing) return null;
  const word = data?.installed ? 'Start' : 'Install';
  return (
    <div data-testid="scheduler-line" className="text-xs">
      <div className="flex items-center justify-between gap-3">
        <p className="text-muted-foreground">
          <PlaceText>Without Mesa's scheduler, a bot works only when you write to it.</PlaceText>
        </p>
        <Button
          type="button"
          size="xs"
          variant="outline"
          disabled={installing}
          onClick={() => void install().then((worked) => worked && props.onInstalled?.())}
        >
          {installing ? 'Installing...' : failed ? 'Try again' : `${word} scheduler`}
        </Button>
      </div>
      {failed && <InstallFailure message={failed} />}
    </div>
  );
}

/** The install where something is turned on that needs it, so both happen on one click. */
export function SchedulerOffer(props: {
  scheduler: Scheduler;
  onInstalled: () => void;
  onDecline: () => void;
}) {
  return (
    <div data-testid="scheduler-offer" className="text-xs">
      <p>
        <PlaceText>It needs Mesa's scheduler, one small background job on this Mac.</PlaceText>
      </p>
      <InstallButton
        scheduler={props.scheduler}
        label="Install and turn on"
        onInstalled={props.onInstalled}
        onDecline={props.onDecline}
      />
    </div>
  );
}

function InstallButton(props: {
  scheduler: Scheduler;
  label: string;
  onInstalled?: () => void;
  onDecline?: () => void;
}) {
  const { installing, failed, install } = props.scheduler;
  return (
    <>
      {failed && <InstallFailure message={failed} />}
      <div className="mt-2 flex gap-1.5">
        <Button
          type="button"
          size="xs"
          disabled={installing}
          onClick={() => void install().then((worked) => worked && props.onInstalled?.())}
        >
          {installing ? 'Installing...' : failed ? 'Try again' : props.label}
        </Button>
        {props.onDecline && (
          <Button type="button" size="xs" variant="ghost" onClick={props.onDecline}>
            Not now
          </Button>
        )}
      </div>
    </>
  );
}

/** Why the install did not work. */
export const InstallFailure = ({ message }: { message: string }) => (
  <ErrorLine className="mt-1.5 text-xs">The scheduler could not be installed: {message}</ErrorLine>
);
