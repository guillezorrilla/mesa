import type { GuardrailCheck } from '@mesa/core';
import { useState, useTransition } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import { guardrailOf } from '../../dialogs/GuardrailDialog';

type Action = 'rewrite' | 'summary' | 'aside';

export function useChatAssist(session: string) {
  const call = useCall();
  const [pending, start] = useTransition();
  const [error, fail] = useState<{ action: Action; message: string }>();
  const [ask, confirm] = useState<{ check: GuardrailCheck; retry: () => void }>();
  const send = (action: Action, text: string, accept: (reply: string) => void, yes = false) => {
    if (!text.trim() || pending) return;
    confirm(undefined);
    fail(undefined);
    start(async () => {
      const result = await call('chat.assist', { session, action, text, yes: yes || undefined });
      if (result.ok) {
        accept(result.data.text);
        return;
      }
      const check = guardrailOf(result.error);
      if (check?.verdict === 'ask' && !yes)
        confirm({ check, retry: () => send(action, text, accept, true) });
      else fail({ action, message: result.error.message });
    });
  };
  return {
    pending,
    error,
    send,
    reset: () => fail(undefined),
    guard: ask && {
      check: ask.check,
      about: 'this text goes to a separate agent request',
      disabled: pending,
      onConfirm: ask.retry,
      onCancel: () => confirm(undefined),
    },
  };
}
