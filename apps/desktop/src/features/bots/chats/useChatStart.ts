import type { Result } from '@mesa/core';
import { useRef, useState } from 'react';
import type { Message } from '@/components/status/Toast';
import { guardrailOf } from '@/features/sessions/dialogs/GuardrailDialog';

import { useAct } from '@/lib/calls/useAct';

/** The start of a separate chat from a dialog: what refused it stays said there. */
export function useChatStart(props: {
  /** Shows the chat `session`, and closes the dialog. */
  show: (session: string) => void;
}) {
  const { act, acting } = useAct();
  const [refused, setRefused] = useState<{ why: string; asks: boolean; left?: string }>();
  // Cancelled while it starts: what comes of it is only said then.
  const cancelled = useRef(false);
  return {
    acting,
    refused,
    /** The words on the button. */
    label: (usual: string) =>
      acting ? 'Starting...' : refused?.left ? 'Open chat' : refused?.asks ? 'Start anyway' : usual,
    /** What was asked for changed, and the yes was for what the guardrail read. */
    changed: () => !refused?.left && setRefused(undefined),
    cancel: () => {
      cancelled.current = true;
    },
    start: <T>(
      call: (yes: boolean | undefined) => Promise<Result<T>>,
      started: (data: T, cancelled: boolean) => Message | undefined,
    ) =>
      void act(async () => {
        // It started without the message, or nobody knows: starting again would make a second one.
        if (refused?.left) {
          props.show(refused.left);
          return undefined;
        }
        const reply = await call(refused?.asks);
        if (reply.ok) return started(reply.data, cancelled.current);
        if (cancelled.current) return { text: reply.error.message, tone: 'alert' };
        // What it blocks outright is not started from here, whoever says yes.
        const asks = guardrailOf(reply.error)?.verdict === 'ask';
        const left = (reply.error.details as { session?: string } | undefined)?.session;
        setRefused({ why: reply.error.message, asks, left });
        return undefined;
      }),
  };
}
