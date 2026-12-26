import type { GuardrailCheck, Result } from '@mesa/core';
import { useState } from 'react';
import { guardrailOf } from './GuardrailDialog';

/** What a guardrail asks a person about before it is done (`what`), waiting in `ask` for their yes. */
export function useGuardrailAsk<T>() {
  const [ask, setAsk] = useState<{ check: GuardrailCheck; what: T }>();
  /** Whether `result` waits for a yes; any other lets go of what waited. */
  const waits = (result: Result<unknown>, what: T, yes: boolean) => {
    const check = result.ok ? undefined : guardrailOf(result.error);
    const asks = check?.verdict === 'ask' && !yes;
    setAsk(asks ? { check, what } : undefined);
    return asks;
  };
  return { ask, waits, cancelAsk: () => setAsk(undefined) };
}
