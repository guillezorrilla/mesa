import { CalendarClock, ChevronDown, Clock, RotateCcw } from 'lucide-react';
import { useState } from 'react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { TimingFields } from './TimingFields';
import { describeTiming, type Timing, timingOf } from './timing';

export function SchedulePicker(props: {
  initial: string;
  value: string;
  onChange: (cron: string) => void;
  disabled?: boolean;
  suffix?: string;
}) {
  const [open, setOpen] = useState(false);
  const summary = describeTiming(timingOf(props.value)).summary ?? props.value;
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <Button
          type="button"
          variant="ghost"
          size="sm"
          data-testid="change-schedule"
          disabled={props.disabled}
          aria-label={`Edit schedule, ${summary}`}
          className="-ml-2 h-auto max-w-full justify-start whitespace-normal py-1 text-left active:bg-picked focus-visible:ring-offset-1 disabled:text-muted-foreground"
        >
          {summary}
          {props.suffix}
          <ChevronDown aria-hidden className="size-3.5 text-muted-foreground" />
        </Button>
      </PopoverTrigger>
      <PopoverContent
        aria-label="Edit schedule"
        align="start"
        sideOffset={6}
        collisionPadding={12}
        className="max-h-[var(--radix-popover-content-available-height)] w-[25rem] max-w-[calc(100vw-1.5rem)] overflow-y-auto rounded-xl p-0 shadow-xl"
      >
        <ScheduleEditor
          initial={props.initial}
          value={props.value}
          close={() => setOpen(false)}
          apply={(cron) => {
            props.onChange(cron);
            setOpen(false);
          }}
        />
      </PopoverContent>
    </Popover>
  );
}

function ScheduleEditor({
  initial,
  value,
  apply,
  close,
}: {
  initial: string;
  value: string;
  apply: (cron: string) => void;
  close: () => void;
}) {
  const [t, set] = useState(() => timingOf(value));
  const edit = (patch: Partial<Timing>) => set({ ...t, ...patch });
  const { mode, days } = t;
  const { expression, summary, error } = describeTiming(t);
  return (
    <form
      className="text-sm"
      onSubmit={(e) => {
        e.preventDefault();
        e.stopPropagation();
        if (expression) apply(expression);
      }}
    >
      <div className="space-y-4 p-4">
        <div className="flex items-center justify-between">
          <h4 className="flex items-center gap-2 font-semibold">
            <CalendarClock aria-hidden className="size-4 text-muted-foreground" /> Schedule
          </h4>
          <Button
            type="button"
            size="xs"
            variant="ghost"
            className="text-muted-foreground"
            disabled={initial === expression}
            onClick={() => set(timingOf(initial))}
          >
            <RotateCcw aria-hidden />
            Reset to default
          </Button>
        </div>
        <SegmentedControl
          wide
          className="[&>button]:px-1.5"
          label="Schedule type"
          options={[
            ['interval', 'Interval'],
            ['daily', 'Daily'],
            ['weekly', 'Weekly'],
            ['monthly', 'Monthly'],
            ['custom', 'Cron'],
          ]}
          value={mode}
          onChange={(next) =>
            edit({
              mode: next,
              days: next === 'weekly' && days === '*' ? '1' : days,
              cron: next === 'custom' ? (expression ?? t.cron) : t.cron,
            })
          }
        />
        <TimingFields value={t} edit={edit} />
        <div aria-live="polite">
          {error ? (
            <ErrorLine>{error}</ErrorLine>
          ) : (
            <div className="flex items-start gap-2">
              <Clock aria-hidden className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
              <div className="min-w-0 break-words">
                <p className="font-medium">{summary}</p>
                <Muted size="xs">
                  {mode === 'monthly' && +t.date > 28
                    ? 'Months without this date are skipped. '
                    : ''}
                  Uses your Mac’s local time
                </Muted>
              </div>
            </div>
          )}
        </div>
      </div>
      <div className="flex justify-end gap-2 border-t bg-panel px-4 py-3">
        <Button type="button" size="sm" variant="ghost" onClick={close}>
          Cancel
        </Button>
        <Button type="submit" size="sm" disabled={!expression}>
          Apply schedule
        </Button>
      </div>
    </form>
  );
}
