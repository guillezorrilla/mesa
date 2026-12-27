import type { Moment } from '@mesa/core';
import { useState, useTransition } from 'react';
import { useToast, warningOf } from '@/components/status/Toast';
import { useCall, useRun } from '@/lib/calls/useCommand';
import type { Lesson } from '@/lib/client/profile/impact';

export function useFeedback(refresh: () => Promise<unknown>) {
  const toast = useToast();
  const run = useRun();
  const call = useCall();
  const [draft, setDraft] = useState<Lesson>();
  const [preview, setPreview] = useState<Lesson>();
  const [error, setError] = useState<string>();
  const [busy, start] = useTransition();

  const close = () => {
    setDraft(undefined);
    setPreview(undefined);
    setError(undefined);
  };
  const mark = (moment: string, reason?: Moment['marked']) =>
    start(async () => {
      if (await run('impact.mark', { moment, ...(reason ? { reason } : { undo: true }) }))
        await refresh();
    });
  const submit = () =>
    start(async () => {
      if (!draft) return;
      setError(undefined);
      const result = await call('impact.lesson', preview ? { ...preview, approve: true } : draft);
      if (!result.ok) return setError(result.error.message);
      if ('preview' in result.data) return setPreview(result.data.preview);
      const warning = warningOf(result.data);
      if (warning) toast(warning.text, warning.tone);
      close();
      await refresh();
    });
  return {
    draft,
    setDraft,
    preview,
    edit: () => setPreview(undefined),
    error,
    busy,
    close,
    mark,
    submit,
  };
}

export type Feedback = ReturnType<typeof useFeedback>;
