import type { Config } from '@mesa/core';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { useResetState } from '@/lib/useResetState';

export const COST_ALERTS = [
  ['dailyAlertUsd', 'Daily', 'today'],
  ['weeklyAlertUsd', 'Weekly', '7d'],
  ['monthlyAlertUsd', 'Monthly', 'month'],
] as const;
type Key = (typeof COST_ALERTS)[number][0];

/** The cost alerts as they are typed, until a saved profile replaces them; all save together. */
export function useCostAlertDraft(usage: Config['usage'], onSaved: () => Promise<void>) {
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
  const valid = (key: Key) => Number.isFinite(amount(key)) && amount(key) >= 0;
  const changed = COST_ALERTS.filter(([key]) => amount(key) !== usage[key]);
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
    edit: (key: Key, text: string) => setDraft((last) => ({ ...last, [key]: text })),
    amount,
    valid,
    canSave: !saving && COST_ALERTS.every(([key]) => valid(key)) && changed.length > 0,
    save,
  };
}
