import type { ChatQueued, GuardrailCheck } from '@mesa/core';
import { use, useState } from 'react';
import { useAct } from '@/lib/calls/useAct';
import { useCall } from '@/lib/calls/useCommand';
import { useKept } from '@/lib/keptValue';
import { guardrailOf } from '../../dialogs/GuardrailDialog';
import { MessageContext } from '../actions/useMessageActions';

type Delivery = 'convert' | 'deliver';

/** An edit belongs to its queue entry. A confirmation retries exactly the reviewed message. */
export function useQueuedMessage(session: string, message: ChatQueued) {
  const [draft, setEdit] = useKept(`${use(MessageContext)?.key}.edit.${message.id}`);
  const edit = message.editing ? (draft ?? message.text) : undefined;
  const [ask, confirm] = useState<{
    check: GuardrailCheck;
    action: Delivery;
    original: ChatQueued;
  }>();
  const [error, setError] = useState<string>();
  const { acting, act } = useAct();
  const call = useCall();
  const change = (action: 'edit' | 'cancel' | 'begin' | 'back' | Delivery, original?: ChatQueued) =>
    void act(async () => {
      const result = await call('chat.submit', {
        action: action === 'begin' || action === 'back' ? 'edit' : action,
        session,
        yes: Boolean(original),
        message: original ?? {
          ...message,
          editing: action === 'begin',
          text: action === 'edit' ? (edit ?? message.text) : message.text,
        },
      });
      confirm(undefined);
      if (!result.ok) {
        const check = guardrailOf(result.error);
        if (
          check?.verdict === 'ask' &&
          !original &&
          (action === 'convert' || action === 'deliver')
        ) {
          confirm({ check, action, original: message });
          return;
        }
        setError(result.error.message);
        return;
      }
      if (action !== 'begin') setEdit(undefined);
      setError(undefined);
    });
  return { edit, setEdit, acting, change, error, ask, confirm };
}
