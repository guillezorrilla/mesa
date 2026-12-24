import type { GuardrailCheck } from '@mesa/core';
import { useState } from 'react';
import { type Message, said } from '@/components/status/Toast';
import { guardrailOf } from '@/features/sessions/dialogs/GuardrailDialog';
import { useAct } from '@/lib/calls/useAct';
import { useCall } from '@/lib/calls/useCommand';

/** A pull request as its form asks for it. */
export type NewPr = { title: string; body: string; base: string; draft: boolean };

/** Pushes a checkout's branch and opens a pull request; a guardrail ask waits in `ask` for a yes. */
export function useCreatePr(
  target: { project: string; checkout?: string },
  onMade: (number: number) => void,
) {
  const call = useCall();
  const { acting, act } = useAct();
  const [ask, setAsk] = useState<{ check: GuardrailCheck; pr: NewPr }>();
  const create = (pr: NewPr, yes = false) =>
    act(async (): Promise<Message | undefined> => {
      const result = await call('prs.create', { ...target, ...pr, yes });
      const check = result.ok ? undefined : guardrailOf(result.error);
      if (check?.verdict === 'ask' && !yes) {
        setAsk({ check, pr });
        return undefined;
      }
      setAsk(undefined);
      if (!result.ok) return { text: result.error.message, tone: 'alert' };
      onMade(result.data.number);
      return said(`Created #${result.data.number}`, result.data);
    });
  return { acting, create, ask, cancelAsk: () => setAsk(undefined) };
}
