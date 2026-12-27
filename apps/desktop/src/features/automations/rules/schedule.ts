/** How often a schedule repeats, in the rule form's order. */
export const REPEATS = [
  ['every', 'Minutes or hours'],
  ['daily', 'Every day'],
  ['weekdays', 'Weekdays'],
  ['weekends', 'Weekends'],
  ['weekly', 'Every week'],
  ['custom', 'Custom (cron)'],
] as const;
export type Repeat = (typeof REPEATS)[number][0];

const minutes = [5, 10, 15, 20, 30].map((n) => [`*/${n} * * * *`, `${n} minutes`] as const);
const hours = [2, 3, 4, 6, 8, 12].map((n) => [`0 */${n} * * *`, `${n} hours`] as const);
/** The intervals to pick from: each one's cron and its words. */
export const INTERVALS = [...minutes, ['0 * * * *', 'hour'] as const, ...hours];

export const WEEKDAYS = [
  ['1', 'Monday'],
  ['2', 'Tuesday'],
  ['3', 'Wednesday'],
  ['4', 'Thursday'],
  ['5', 'Friday'],
  ['6', 'Saturday'],
  ['0', 'Sunday'],
] as const;

/** The form's schedule fields, by the names they are sent under. */
export type Schedule = {
  repeat: Repeat;
  every: string;
  active: string;
  time: string;
  weekday: string;
  cron: string;
};

/** The weekday field of each repeat that has a time; a week's own is its picked day. */
const DAYS: Partial<Record<Repeat, string>> = { daily: '*', weekdays: '1-5', weekends: '0,6' };

/** The fields a saved cron starts the form on: the choice that makes it, else Custom. */
export function scheduleOf(cron?: string): Schedule {
  const start: Schedule = {
    repeat: 'daily',
    every: INTERVALS[0]?.[0] ?? '',
    active: '*',
    time: '09:00',
    weekday: '1',
    cron: cron ?? '',
  };
  if (!cron) return start;
  const fields = cron.trim().split(/\s+/);
  const [minute = '', hour = '', day, month, weekday = ''] = fields;
  const plain = [...fields.slice(0, 4), '*'].join(' ');
  if (Object.values(DAYS).includes(weekday) && INTERVALS.some(([every]) => every === plain))
    return { ...start, repeat: 'every', every: plain, active: weekday };
  const time = `${hour.padStart(2, '0')}:${minute.padStart(2, '0')}`;
  if (day === '*' && month === '*' && /^\d\d:\d\d$/.test(time)) {
    const repeat = REPEATS.find(([id]) => DAYS[id] === weekday)?.[0];
    if (repeat) return { ...start, repeat, time };
    const picked = weekday === '7' ? '0' : weekday;
    if (WEEKDAYS.some(([id]) => id === picked))
      return { ...start, repeat: 'weekly', time, weekday: picked };
  }
  return { ...start, repeat: 'custom' };
}

/** The cron the form's schedule fields make; empty while its time is. */
export function cronOf(data: FormData): string {
  const value = (name: keyof Schedule) => String(data.get(name) ?? '');
  const repeat = value('repeat');
  if (repeat === 'every') return value('every').replace(/\*$/, value('active') || '*');
  if (repeat === 'custom') return value('cron');
  const [hour, minute] = value('time').split(':');
  if (!hour || !minute) return '';
  const days = REPEATS.find(([id]) => id === repeat)?.[0];
  return `${Number(minute)} ${Number(hour)} * * ${(days && DAYS[days]) ?? value('weekday')}`;
}
