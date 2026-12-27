import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { asDays, dayIds, presets, type Timing, WEEKDAYS } from './timing';

export function TimingFields({
  value: t,
  edit,
}: {
  value: Timing;
  edit: (patch: Partial<Timing>) => void;
}) {
  const { mode, unit, days } = t;
  return (
    <>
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
        <ActiveDays days={days} onChange={(days) => edit({ days })} />
      )}
    </>
  );
}

function ActiveDays({ days, onChange }: { days: string; onChange: (days: string) => void }) {
  const selected = dayIds(days);
  return (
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
              onClick={() => onChange(key)}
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
              onChange(asDays(next));
            }}
          >
            {name.slice(0, 3)}
          </Button>
        ))}
      </div>
    </div>
  );
}
