import type { SourceReview } from '@mesa/core';
import { useState, useTransition } from 'react';
import { useCall } from '@/lib/calls/useCommand';

type Choice = 'confirm' | 'dismiss' | 'supersede';

export function useSourceReview(
  review: SourceReview,
  pin: (review?: SourceReview) => void,
  done: (receipt?: string) => Promise<void>,
) {
  const call = useCall();
  const [choice, setChoice] = useState<Choice>();
  const [error, setError] = useState<string>();
  const [busy, start] = useTransition();
  const choose = (value?: Choice) => {
    setError(undefined);
    pin(value ? review : undefined);
    setChoice(value);
  };
  const submit = (form: HTMLFormElement) => {
    if (!choice) return;
    const fields = new FormData(form);
    const text = (key: string) => String(fields.get(key) ?? '').trim();
    const { project, path } = review;
    const id = review.preview ?? review.id;
    start(async () => {
      const result =
        choice === 'supersede' && !review.other
          ? await call('vault.replace', {
              id,
              project,
              path,
              title: text('title'),
              decision: text('decision'),
              rationale: text('rationale'),
            })
          : await call('vault.review', { id, action: choice, by: text('by') });
      if (!result.ok) {
        setError(result.error.message);
        return;
      }
      choose();
      await done(result.data.receipt?.path);
    });
  };
  return { choose, choice, submit, busy, error };
}
