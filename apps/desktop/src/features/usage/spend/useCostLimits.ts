import type { Config } from '@mesa/core';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { useResetState } from '@/lib/useResetState';

export const COST_LIMITS = [
  ['dailyAlertUsd', 'Daily', 'today'],
  ['weeklyAlertUsd', 'Weekly', '7d'],
  ['monthlyAlertUsd', 'Monthly', 'month'],
] as const;
type Key = (typeof COST_LIMITS)[number][0];

/** The cost limits as they are typed, until a saved profile replaces them; all save together. */
export function useCostLimits(usage: Config['usage'], onSaved: () => Promise<void>) {
  const run = useRun();
  const { acting: saving, act } = useAct();
  const shown = (key: Key) => (usage[key] ? String(usage[key]) : '');
  const [draft, setDraft] = useResetState<Record<Key, string>>(
    {
      dailyAlertUsd: shown('dailyAlertUsd'),
      weeklyAlertUsd: shown('weeklyAlertUsd'),
      monthlyAlertUsd: shown('monthlyAlertUsd'),
    },
    usage,
  );
  const amount = (key: Key) => (draft[key].trim() === '' ? 0 : Number(draft[key]));
  const valid = COST_LIMITS.every(([key]) => Number.isFinite(amount(key)) && amount(key) >= 0);
  const changed = COST_LIMITS.filter(([key]) => amount(key) !== usage[key]);
  const save = () =>
    act(async () => {
      try {
        for (const [key] of changed)
          if (!(await run('config.set', { path: `usage.${key}`, value: amount(key) }))) break;
      } finally {
        // Limits saved before a failure still show as saved.
        await onSaved();
      }
      return undefined;
    });
  return {
    draft,
    type: (key: Key, text: string) => setDraft((last) => ({ ...last, [key]: text })),
    amount,
    canSave: !saving && valid && changed.length > 0,
    save,
  };
}
