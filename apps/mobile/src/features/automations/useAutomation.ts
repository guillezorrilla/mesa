import type { PhoneAutomation, PhoneCall } from '@mesa/core/phone';
import { useOptimistic, useTransition } from 'react';
import { Alert } from 'react-native';
import { haptic } from '@/lib/haptics';
import { SLOW_MS } from '../mac/slowCall';
import { tryCall } from '../mac/tryCall';
import { useMac } from '../mac/useMac';

type Change = Extract<PhoneCall, { method: 'automation-set' | 'automation-run' }>;

export function useAutomation(rule: PhoneAutomation, again: () => Promise<void>) {
  const link = useMac();
  const [busy, start] = useTransition();
  const [enabled, show] = useOptimistic(rule.enabled);
  const [running, showRunning] = useOptimistic(false);
  const { name, run } = rule;
  const change = (request: Change) =>
    start(async () => {
      if (request.method === 'automation-set') show(request.enabled);
      else showRunning(true);
      const { error } = await tryCall(link, () => link.call(request, SLOW_MS));
      if (error) {
        haptic('error');
        Alert.alert(name, error);
      }
      await again();
    });
  const toggle = (enabled: boolean) =>
    change({ method: 'automation-set', name, revision: rule.revision, enabled });
  const runNow = () => {
    if ('reason' in run) return;
    const send = () =>
      change({ method: 'automation-run', name, revision: run.revision, yes: run.ask });
    if (!run.ask) return send();
    const target = run.target ? ` for ${run.target}` : '';
    Alert.alert(`Run "${name}"${target} now?`, 'This rule needs your approval before it runs.', [
      { text: 'Cancel', style: 'cancel' },
      { text: 'Run now', onPress: send },
    ]);
  };
  return { enabled, busy, running, toggle, runNow };
}
