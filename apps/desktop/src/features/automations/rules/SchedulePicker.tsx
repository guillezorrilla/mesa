import { CalendarClock, ChevronDown, Clock, RotateCcw } from 'lucide-react';
import { useState } from 'react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { WEEKDAYS } from './schedule';
import { asDays, dayIds, describeTiming, presets, type Timing, timingOf } from './timing';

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
  const { mode, days, unit } = t;
  const { expression, summary, error } = describeTiming(t);
  const selected = dayIds(days);
  const save = () => {
    if (expression) apply(expression);
  };
  return (
    <form
      className="text-sm"
      onSubmit={(e) => {
        e.preventDefault();
        e.stopPropagation();
        save();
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
        {mode === 'custom' ? (
          <label htmlFor="schedule-expression" className="grid gap-1.5">
            Cron expression
            <Input
              id="schedule-expression"
              className="font-mono"
              value={t.cron}
              onChange={(e) => edit({ cron: e.target.value })}
            />
          </label>
        ) : mode === 'interval' ? (
          <div className="flex items-center gap-3">
            <span>Every</span>
            <Input
              aria-label="Repeat every"
              type="number"
              min={1}
              max={unit === 'minutes' ? 60 : 24}
              className="w-20 text-center tabular-nums"
              value={t.amount}
              onChange={(e) => edit({ amount: e.target.value })}
            />
            <SegmentedControl
              wide
              className="flex-1"
              label="Interval unit"
              options={[
                ['minutes', 'Minutes'],
                ['hours', 'Hours'],
              ]}
              value={unit}
              onChange={(unit) => edit({ unit, amount: unit === 'hours' ? '1' : '15' })}
            />
          </div>
        ) : (
          <div className="flex flex-wrap items-center gap-2">
            {mode === 'monthly' && (
              <>
                <span>Day</span>
                <Input
                  aria-label="Day of month"
                  type="number"
                  min={1}
                  max={31}
                  value={t.date}
                  className="w-16"
                  onChange={(e) => edit({ date: e.target.value })}
                />
              </>
            )}
            <span>{mode === 'monthly' ? 'at' : 'Run at'}</span>
            <Input
              aria-label="Run at"
              type="time"
              className="w-auto flex-1 tabular-nums"
              value={t.time}
              onChange={(e) => edit({ time: e.target.value })}
            />
          </div>
        )}
        {(mode === 'interval' || mode === 'weekly') && (
          <div className="space-y-2.5">
            <div className="flex flex-wrap items-center justify-between gap-1">
              <span className="font-medium">Run on</span>
              <div className="flex">
                {presets.map(([key, name]) => (
                  <Button
                    key={key}
                    type="button"
                    size="xs"
                    variant="ghost"
                    aria-pressed={days === key}
                    className="text-muted-foreground aria-pressed:text-state-idle"
                    onClick={() => edit({ days: key })}
                  >
                    {name}
                  </Button>
                ))}
              </div>
            </div>
            <div className="grid grid-cols-7 gap-1.5">
              {WEEKDAYS.map(([id, name]) => (
                <Button
                  key={id}
                  type="button"
                  aria-label={name}
                  aria-pressed={selected.includes(id)}
                  size="sm"
                  variant="outline"
                  className="px-0 text-xs text-muted-foreground aria-pressed:border-state-idle/45 aria-pressed:bg-state-idle/10 aria-pressed:text-state-idle"
                  onClick={() => {
                    const next = WEEKDAYS.filter(([day]) => selected.includes(day) !== (day === id))
                      .map(([day]) => day)
                      .join('');
                    edit({ days: asDays(next) });
                  }}
                >
                  {name.slice(0, 3)}
                </Button>
              ))}
            </div>
          </div>
        )}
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
