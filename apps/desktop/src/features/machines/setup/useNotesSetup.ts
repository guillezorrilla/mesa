import type { SetupStep, SetupStepId } from '@mesa/core';
import { useState } from 'react';
import type { StepState } from '@/components/steps/StepMark';
import { runSteps, type StartStep } from '@/lib/calls/runSteps';
import { useAct } from '@/lib/calls/useAct';
import { usePlace } from '@/lib/place/usePlace';
import { NO_ANSWER } from '../machineWords';
import type { Look } from './useSetup';

/** Does what is left of the vault, the services and the Mac's copy, one after the other, up to one that fails. */
export function useNotesSetup(machine: string, onLook: Look) {
  const { mac } = usePlace();
  const { acting, act } = useAct();
  const [ran, setRan] = useState<StartStep[]>([]);
  const [error, setError] = useState<string>();
  const start = (steps: readonly SetupStep[], vault: 'new' | 'send') =>
    void act(async () => {
      if (!mac) return undefined;
      setError(undefined);
      const name = { name: machine };
      const calls: Partial<
        Record<SetupStepId, () => Promise<{ ok: true } | { ok: false; error: { message: string } }>>
      > = {
        vault: () => mac.call(`machines.vault.${vault}`, name),
        restart: () => mac.call('machines.restart', name),
        copy: () => mac.call('machines.vault.sync', name),
      };
      await runSteps(
        steps
          .filter((step) => step.state === 'todo' || step.state === 'waits')
          .map(({ id }) => ({
            label: id,
            run: async () => {
              const answer = await calls[id]?.().catch(
                () => ({ ok: false, error: { message: NO_ANSWER } }) as const,
              );
              if (answer && !answer.ok) setError(answer.error.message);
              return answer?.ok;
            },
          })),
        setRan,
      );
      await onLook();
      return undefined;
    });
  /** How a step stands: what this run did of it, until the machine was read again. */
  const stateOf = (step: SetupStep): StepState => {
    const mine = ran.find(({ label }) => label === step.id)?.state;
    if (mine === 'failed' || (acting && mine)) return step.state === 'done' ? 'done' : mine;
    return step.state === 'done' ? 'done' : 'todo';
  };
  /** Forgets how the last run went, once the person leaves out what failed. */
  const clear = () => {
    setRan([]);
    setError(undefined);
  };
  return { acting, error, start, stateOf, clear };
}
