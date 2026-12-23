import type { CompanyCheck, CompanyPartId, CompanySetup } from '@mesa/core';
import { useEffect, useRef, useState } from 'react';
import { type CommandError, useCall, useCommand } from '@/lib/useCommand';

export type StepId = 'parts' | CompanyPartId | 'finish';
/** What was refused: under its `field`, or `tried` for real without success. */
export type Wrong = { message: string; field?: string; tried?: boolean };

/** How long "It works" stays before the next step opens. */
const WORKS_MS = 900;

const wrongOf = (error: CommandError): Wrong => {
  const field = (error.details as { field?: unknown } | undefined)?.field;
  return { message: error.message, field: typeof field === 'string' ? field : undefined };
};

const stepsOf = (setup: CompanySetup | undefined): StepId[] => [
  'parts',
  ...(setup?.parts.filter(({ picked }) => picked).map(({ id }) => id) ?? []),
  'finish',
];

/**
 * The guide's place in a setup (CONTEXT.md, Company setup) and the one way on: a step's answers are
 * saved, tried for real where that can be, and the next step opens. It starts where something is left
 * to fill in.
 */
export function useCompanyGuide(team: string | undefined) {
  const call = useCall();
  const read = useCommand('company.show', { team });
  const setup = read.data;
  const [at, setAt] = useState<StepId>();
  const [wrong, setWrong] = useState<Wrong>();
  const [busy, setBusy] = useState<'saving' | 'trying'>();
  const [works, setWorks] = useState<CompanyCheck>();
  /** A step left behind takes no answer of a try that is still going on. */
  const turn = useRef(0);
  useEffect(
    () => () => {
      turn.current++;
    },
    [],
  );
  const left = setup?.parts.find(({ picked, done }) => picked && !done)?.id;
  const step = at ?? left ?? 'parts';
  const go = (to: StepId | undefined) => {
    turn.current++;
    setWrong(undefined);
    setWorks(undefined);
    setBusy(undefined);
    if (to) setAt(to);
  };
  const beside = (by: number, of = setup) => stepsOf(of)[stepsOf(of).indexOf(step) + by];
  /** Saves with `ask`; the setup it answered, or none when it was refused. */
  const saved = async (ask: () => ReturnType<typeof call<'company.set'>>) => {
    go(step);
    setBusy('saving');
    const mine = turn.current;
    const answer = await ask();
    if (mine !== turn.current) return undefined;
    setBusy(undefined);
    if (!answer.ok) {
      setWrong(wrongOf(answer.error));
      return undefined;
    }
    read.mutate(() => answer.data);
    return answer.data;
  };
  return {
    setup,
    error: read.error,
    refresh: read.refresh,
    steps: stepsOf(setup),
    step,
    wrong,
    busy,
    works,
    back: step === 'parts' ? undefined : () => go(beside(-1)),
    next: () => go(beside(1)),
    /** An answer changed, so what was said of the last one goes. */
    changed: () => go(step),
    /** Opens step `to`. */
    go: (to: StepId) => go(to),
    pick: async (name: string, parts: CompanyPartId[]) => {
      const next = await saved(() => call('company.parts', { team, name, parts }));
      if (next) go(beside(1, next));
    },
    /** Saves `answers` for `part` and goes on; with `tries`, once a try of them worked. */
    answer: async (
      part: CompanyPartId,
      answers: Record<string, unknown>,
      tries?: { key?: string },
    ) => {
      const next = await saved(() => call('company.set', { team, part, answers }));
      if (!next) return;
      if (!tries || next.parts.find(({ id }) => id === part)?.passed) return go(beside(1, next));
      setBusy('trying');
      const mine = turn.current;
      const tried = await call('company.check', { team, part, ...tries });
      if (mine !== turn.current) return;
      setBusy(undefined);
      if (!tried.ok) return setWrong({ ...wrongOf(tried.error), tried: true });
      setWorks(tried.data);
      void read.refresh();
      // Nobody has to approve a change there: that is read before going on.
      if (part === 'library' && tried.data.asksApproval !== true) return;
      setTimeout(() => mine === turn.current && go(beside(1, next)), WORKS_MS);
    },
  };
}

export type CompanyGuide = ReturnType<typeof useCompanyGuide>;
