import { cronFields, cronWords, dayTime } from '@mesa/core/browser';
export const WEEKDAYS = [
  ['1', 'Monday'],
  ['2', 'Tuesday'],
  ['3', 'Wednesday'],
  ['4', 'Thursday'],
  ['5', 'Friday'],
  ['6', 'Saturday'],
  ['0', 'Sunday'],
] as const;

export type Timing = {
  mode: 'interval' | 'daily' | 'weekly' | 'monthly' | 'custom';
  unit: 'minutes' | 'hours';
  amount: string;
  days: string;
  time: string;
  date: string;
  cron: string;
};

export const presets = [
  ['*', 'Every day'],
  ['1-5', 'Weekdays'],
  ['0,6', 'Weekends'],
] as const;
export const dayIds = (days: string) =>
  days === '*'
    ? '1234560'
    : days === '1-5'
      ? '12345'
      : days === '0,6'
        ? '60'
        : days.replaceAll(',', '');
export const asDays = (ids: string) =>
  presets.find(([key]) => dayIds(key) === ids)?.[0] ?? ids.split('').join(',');

export function timingOf(cron: string): Timing {
  const [minute = '', hour = '', date = '', month, weekday = ''] = cron.trim().split(/\s+/);
  const days = weekday === '7' ? '0' : weekday;
  const t: Timing = {
    mode: 'custom',
    unit: 'minutes',
    amount: '15',
    days: '*',
    time: '09:00',
    date: '1',
    cron,
  };
  if (month !== '*') return t;
  const time =
    /^\d+$/.test(hour) && /^\d+$/.test(minute)
      ? `${hour.padStart(2, '0')}:${minute.padStart(2, '0')}`
      : '';
  if (days === '*' && /^\d+$/.test(date) && time) return { ...t, mode: 'monthly', time, date };
  if (date !== '*' || !/^(\*|1-5|[0-6](,[0-6])*)$/.test(days)) return t;
  if (time) return { ...t, mode: days === '*' ? 'daily' : 'weekly', time, days };
  const minutes = hour === '*' && /^\*(\/\d+)?$/.test(minute);
  const hours = minute === '0' && /^\*(\/\d+)?$/.test(hour);
  if (!minutes && !hours) return t;
  const amount = (minutes ? minute : hour).split('/')[1] ?? '1';
  if ((minutes ? 60 : 24) % Number(amount)) return t;
  return { ...t, mode: 'interval', amount, unit: minutes ? 'minutes' : 'hours', days };
}

export function describeTiming(t: Timing) {
  const { mode, unit, amount, days, date, time, cron } = t;
  if (mode === 'custom') {
    try {
      cronFields(cron);
      return { expression: cron, summary: cronWords(cron) };
    } catch {
      return { error: 'Use five valid cron fields, such as 0 9 * * 1-5.' };
    }
  }
  const [hour, minute] = time.split(':').map(Number);
  const said = time && dayTime(String(hour), String(minute));
  if (mode !== 'interval' && !time) return { error: 'Choose a time.' };
  if (mode === 'monthly') {
    if (!Number.isInteger(+date) || +date < 1 || +date > 31)
      return { error: 'Enter a day from 1 to 31.' };
    return {
      expression: `${minute} ${hour} ${+date} * *`,
      summary: `Day ${+date} of each month at ${said}`,
    };
  }
  if (mode === 'daily')
    return { expression: `${minute} ${hour} * * *`, summary: `Every day at ${said}` };
  if (!days) return { error: 'Choose at least one day.' };
  const ids = dayIds(days);
  const daysLabel =
    presets.find(([key]) => key === days)?.[1] ??
    WEEKDAYS.filter(([id]) => ids.includes(id))
      .map(([, name]) => (ids.length === 1 ? `${name}s` : name.slice(0, 3)))
      .join(', ');
  if (mode === 'weekly')
    return { expression: `${minute} ${hour} * * ${days}`, summary: `${daysLabel} at ${said}` };
  const n = Number(amount);
  const minutes = unit === 'minutes';
  // A step that does not divide the clock repeats early at the next hour or midnight.
  if (!Number.isInteger(n) || n < 1 || (minutes ? 60 : 24) % n)
    return {
      error: minutes
        ? 'Choose 1, 2, 3, 4, 5, 6, 10, 12, 15, 20, 30 or 60 minutes.'
        : 'Choose 1, 2, 3, 4, 6, 8, 12 or 24 hours.',
    };
  const step = n === 1 ? '*' : `*/${n}`;
  const clock = minutes ? (n === 60 ? '0 *' : `${step} *`) : n === 24 ? '0 0' : `0 ${step}`;
  const frequency = n === 1 ? unit.slice(0, -1) : `${n} ${unit}`;
  const suffix =
    days === '*'
      ? ''
      : ` on ${days === '1-5' || days === '0,6' ? daysLabel.toLowerCase() : daysLabel}`;
  return { expression: `${clock} * * ${days}`, summary: `Every ${frequency}${suffix}` };
}
