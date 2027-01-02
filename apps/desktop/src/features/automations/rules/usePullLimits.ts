import type { AutomationRule } from '@mesa/core';
import { GENERAL_PROJECT } from '@mesa/core/browser';
import { useState } from 'react';
import { useCommandWhen } from '@/lib/calls/useCommand';
import type { PullLimits } from '@/lib/client/bots/automations';

/**
 * What the pull requests of `project` can be limited by, and how many that are open now are within the
 * limits as the fields were last left: each look asks the project's host, so none is made while typing.
 */
export function usePullLimits(project: string | undefined, rule?: Partial<AutomationRule>) {
  const [limits, setLimits] = useState<PullLimits>({
    author: rule?.author,
    label: rule?.label,
    into: rule?.into,
  });
  const [typing, setTyping] = useState(false);
  const on = Boolean(project) && project !== GENERAL_PROJECT;
  const all = useCommandWhen(on, 'automations.pulls', { project: project ?? '' }).data;
  const labels = all?.hasLabels !== false;
  const asked = { ...limits, label: labels ? limits.label : undefined };
  const limited = Object.values(asked).some(Boolean);
  const reads = on && limited && !typing && all?.state === 'ready';
  const some = useCommandWhen(reads, 'automations.pulls', { project: project ?? '', ...asked });
  return {
    known: all,
    labels,
    /** The open ones within the limits; none while it is not known. */
    found: reads && some.data?.state === 'ready' ? some.data : undefined,
    typing: () => setTyping(true),
    /** The field of the limit `key` was left with `value`. */
    left: (key: keyof PullLimits, value: string) => {
      setTyping(false);
      setLimits((was) => ({ ...was, [key]: value.trim() || undefined }));
    },
  };
}
