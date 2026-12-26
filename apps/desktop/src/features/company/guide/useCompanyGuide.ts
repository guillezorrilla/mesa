import type { CompanyPartId, CompanySetup, CompanyStepId } from '@mesa/core';
import { useEffect, useRef, useState } from 'react';
import { type CommandError, useCall, useCommand } from '@/lib/calls/useCommand';
import type { CallArgs, CommandName } from '@/lib/client';

/** A step, or the end of the guide. */
export type StepId = CompanyStepId | 'end';
export type Wrong = {
  message: string;
  /** The field it is said under. */
  field?: string;
  /** What the provider said an account belongs to, when the company's list has it not. */
  company?: string;
  /** The answers are kept, and only the try of them failed. */
  tried?: boolean;
};

const wrongOf = ({ message, details }: CommandError): Wrong => {
  const told = (details ?? {}) as Record<string, unknown>;
  const text = (key: string) => (typeof told[key] === 'string' ? told[key] : undefined);
  return { message, field: text('field'), company: text('company') };
};

const firstLeft = (setup: CompanySetup): StepId =>
  setup.steps.find(({ state }) => state === 'to-do')?.id ?? 'end';

/**
 * The guide's place in a setup (CONTEXT.md, Company setup). It opens where something is left to do, and
 * every answer is saved as it is given, so it can be closed at any time.
 */
export function useCompanyGuide(team: string | undefined) {
  const call = useCall();
  const read = useCommand('company.show', { team });
  const setup = read.data;
  const [at, setAt] = useState<StepId>();
  const [wrong, setWrong] = useState<Wrong>();
  const [busy, setBusy] = useState(false);
  /** A step left behind takes no answer of what is still going on. */
  const turn = useRef(0);
  useEffect(
    () => () => {
      turn.current++;
    },
    [],
  );
  const step = at ?? (setup ? firstLeft(setup) : 'company');
  const go = (to: StepId) => {
    turn.current++;
    setWrong(undefined);
    setBusy(false);
    setAt(to);
  };
  /** Runs a command for this step; none when it was refused, which the step then says. */
  const run = async <K extends CommandName>(name: K, ...args: CallArgs<K>) => {
    go(step);
    setBusy(true);
    const mine = turn.current;
    const answer = await call(name, ...args);
    if (mine !== turn.current) {
      void read.refresh();
      return undefined;
    }
    setBusy(false);
    if (answer.ok) return answer.data;
    setWrong(wrongOf(answer.error));
    return undefined;
  };
  const kept = (next: CompanySetup | undefined) => {
    if (next) read.mutate(() => next);
    return next;
  };
  const next = (now = setup) => now && go(firstLeft(now));
  /** Goes on once `answer` is kept; one that was refused stays. */
  const onward = async (answer: CompanySetup | Promise<CompanySetup | undefined>) => {
    const now = await answer;
    if (now) next(now);
  };
  const later = async (part: CompanyPartId) => kept(await run('company.later', { team, part }));
  return {
    team,
    setup,
    error: read.error,
    refresh: read.refresh,
    step,
    wrong,
    busy,
    run,
    go,
    /** What was said of the last answer goes. */
    clear: () => go(step),
    /** Opens the first step that `now` leaves to do. */
    next,
    onward,
    name: async (name: string) => kept(await run('company.parts', { team, name, parts: [] })),
    set: async (part: CompanyPartId, answers: Record<string, unknown>) =>
      kept(await run('company.set', { team, part, answers })),
    later,
    /** Leaves `part` out and goes on. */
    notNow: (part: CompanyPartId) => onward(later(part)),
    checked: async () => kept(await run('company.checked', { team })),
    sent: async (to: 'macs' | 'people') => kept(await run('company.sent', { team, to })),
    /** Tries what was answered for real; `key` goes nowhere else. */
    attempt: async (part: CompanyPartId, key?: string) => {
      const tried = await run('company.check', { team, part, key });
      if (tried) await read.refresh();
      else setWrong((said) => said && { ...said, tried: true });
      return tried;
    },
  };
}

export type CompanyGuide = ReturnType<typeof useCompanyGuide>;
