import {
  lookRuns,
  lookWhen,
  type PhoneBotRule,
  type PhoneBotSchedule,
  PRESETS,
} from '@mesa/core/phone';

type Preset = keyof typeof PRESETS;
type Runs = Parameters<typeof import('@mesa/core/phone').runWords>[0];

/** One way the bot wakes by itself, as the Mac's Schedule has it. */
export type ScheduleLine = Runs & {
  key: string;
  name: string;
  kind: Preset | 'clock' | 'event' | 'look';
  when?: string;
  on: boolean;
  past: PhoneBotRule['runs'];
};

const isPreset = (preset: unknown): preset is Preset => String(preset) in PRESETS;

const ruleLine = (rule: PhoneBotRule): ScheduleLine => ({
  key: rule.name,
  name: isPreset(rule.preset) ? PRESETS[rule.preset] : rule.name,
  kind: isPreset(rule.preset) ? rule.preset : rule.timed ? 'clock' : 'event',
  when: rule.when,
  on: rule.on,
  next: rule.next,
  last: rule.last,
  past: rule.runs,
});

/** The Mac's groups in its order: the rules, its Heartbeat and check-ins, those never set too, and its look. */
export function scheduleLines({ rules, look }: PhoneBotSchedule) {
  const own = (preset: Preset): ScheduleLine => {
    const rule = rules.find((each) => each.preset === preset);
    if (rule) return ruleLine(rule);
    const none = { next: null, last: null, past: [], on: false };
    return { ...none, key: preset, name: PRESETS[preset], kind: preset };
  };
  const looks = look.every !== 'off';
  return {
    automations: rules.filter(({ preset }) => !isPreset(preset)).map(ruleLine),
    own: (Object.keys(PRESETS) as Preset[]).map(own),
    look: {
      ...lookRuns(look),
      key: 'look',
      name: 'Look around',
      kind: 'look',
      when: looks ? lookWhen(look) : undefined,
      on: looks,
      past: [],
    } satisfies ScheduleLine,
  };
}
