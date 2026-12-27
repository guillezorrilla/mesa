import { type ReactNode, useState } from 'react';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { PlaceText } from '@/lib/place/PlaceText';
import { INTERVALS, REPEATS, scheduleOf, WEEKDAYS } from './schedule';

/**
 * When a schedule runs, picked in plain words: how often, then its interval, its day and time, or
 * a cron for the rest. Every field stays in the form (cronOf reads them), the unused ones hidden,
 * so a choice made before comes back.
 */
export function ScheduleField(props: {
  /** The saved rule's cron, which the fields start on. */
  cron?: string;
  /** Skip validation when a setup step is hidden. */
  required?: boolean;
}) {
  const start = scheduleOf(props.cron);
  const [repeat, setRepeat] = useState(start.repeat);
  const timed = repeat !== 'every' && repeat !== 'custom';
  const field = (id: string, label: string, shown: boolean, control: ReactNode) => (
    <div hidden={!shown}>
      <Label htmlFor={`automation-${id}`} className="pb-1 text-xs text-muted-foreground">
        <PlaceText>{label}</PlaceText>
      </Label>
      {control}
    </div>
  );
  const options = (list: readonly (readonly [string, string])[]) =>
    list.map(([value, label]) => (
      <NativeSelectOption key={value} value={value}>
        {label}
      </NativeSelectOption>
    ));
  return (
    <div className="space-y-2">
      {field(
        'repeat',
        'Repeat',
        true,
        <NativeSelect
          id="automation-repeat"
          name="repeat"
          value={repeat}
          onChange={({ target }) => {
            const found = REPEATS.find(([id]) => id === target.value);
            if (found) setRepeat(found[0]);
          }}
        >
          {options(REPEATS)}
        </NativeSelect>,
      )}
      {field(
        'every',
        'Every',
        repeat === 'every',
        <NativeSelect id="automation-every" name="every" defaultValue={start.every}>
          {options(INTERVALS)}
        </NativeSelect>,
      )}
      {field(
        'active',
        'Active days',
        repeat === 'every',
        <NativeSelect id="automation-active" name="active" defaultValue={start.active}>
          <option value="*">Every day</option>
          <option value="1-5">Weekdays</option>
          <option value="0,6">Weekends</option>
        </NativeSelect>,
      )}
      {field(
        'weekday',
        'On',
        repeat === 'weekly',
        <NativeSelect id="automation-weekday" name="weekday" defaultValue={start.weekday}>
          {options(WEEKDAYS)}
        </NativeSelect>,
      )}
      {field(
        'time',
        "At (your Mac's time)",
        timed,
        <Input
          id="automation-time"
          name="time"
          type="time"
          required={timed && props.required !== false}
          defaultValue={start.time}
        />,
      )}
      {field(
        'cron',
        'Cron (minute hour day month weekday)',
        repeat === 'custom',
        <Input
          id="automation-cron"
          name="cron"
          required={repeat === 'custom' && props.required !== false}
          placeholder="0 9 * * 1-5"
          defaultValue={start.cron}
        />,
      )}
    </div>
  );
}
