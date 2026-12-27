import type {
  DecisionDeliveryStatus,
  InstructionStatus,
  KeptReport,
  SessionRecord,
} from '@mesa/core';
import { useState } from 'react';
import { hookAgents } from '@/features/hooks/hookAgents';
import { useCall, useCommandWhen } from '@/lib/calls/useCommand';

/** Session `id`'s record, read each time its details `open`. */
export function useSessionDetails(id: string) {
  const call = useCall();
  const [record, setRecord] = useState<
    SessionRecord & {
      instructions: InstructionStatus;
      vault: InstructionStatus;
      decisions: DecisionDeliveryStatus;
      report?: KeptReport;
      depth?: number;
    }
  >();
  const [error, setError] = useState<string>();
  const [loading, setLoading] = useState(false);
  // Decision assistance is read once the details open, as the rest is.
  const [opened, setOpened] = useState(false);
  const open = () => {
    setOpened(true);
    setLoading(true);
    void call('sessions.show', { id }).then((result) => {
      if (result.ok) {
        setRecord(result.data);
        setError(undefined);
      } else setError(result.error.message);
      setLoading(false);
    });
  };
  const conflict = record?.instructions.state === 'conflicting';
  const hooks = useCommandWhen(conflict, 'hooks.status');
  const needsUpdate =
    conflict &&
    hooks.data?.needsUpdate &&
    hookAgents(hooks.data).some(({ agent, file }) => agent === record.agent && file.stale);
  return { record, error, loading, opened, open, needsUpdate };
}
