import type {
  DecisionDeliveryStatus,
  InstructionStatus,
  KeptReport,
  SessionRecord,
} from '@mesa/core';
import { useState, useTransition } from 'react';
import { useCall } from '@/lib/calls/useCommand';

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
  const [retrying, retry] = useTransition();
  const [failure, setRetryError] = useState<{ at: string; message: string }>();
  const retryError = failure && record?.capture?.at === failure.at ? failure.message : undefined;
  const retryCapture = () => {
    if (retrying || record?.capture?.state !== 'failed') return;
    const at = record.capture.at;
    setRetryError(undefined);
    retry(async () => {
      const result = await call('vault.capture', { session: id });
      if (!result.ok) setRetryError({ at, message: result.error.message });
      else if (!result.data.ok)
        setRetryError({ at, message: result.data.reason ?? 'Capture failed' });
      open();
    });
  };
  const needsUpdate = record?.instructions.fix === 'hooks update';
  return { record, error, loading, opened, open, needsUpdate, retryCapture, retrying, retryError };
}
