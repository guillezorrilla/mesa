import { useEffect, useRef, useState } from 'react';

const STEPS = ['create', 'app', 'delayed', 'bot', 'me', 'invite'] as const;
export type Step = (typeof STEPS)[number];

const without = (steps: readonly Step[], gone: readonly Step[]) =>
  steps.filter((step) => !gone.includes(step));

/**
 * The steps of Slack's setup, one open at a time: which are passed, which is open, and what has the
 * focus. `again` when Slack was connected before; `loaded` changes as a step gets what it waits
 * for, so that its control can take the focus.
 */
export function useSetupSteps({ again, loaded }: { again: boolean; loaded: unknown }) {
  // Again, its app is there and set up, the person is known and it is in its channels.
  const [passed, setPassed] = useState<readonly Step[]>(
    again ? ['create', 'delayed', 'me', 'invite'] : [],
  );
  const [open, setOpen] = useState<Step | undefined>(again ? 'app' : 'create');
  const ready = (['app', 'bot', 'me'] as const).every((step) => passed.includes(step));
  const list = useRef<HTMLOListElement>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `loaded` brings the control to focus.
  useEffect(() => {
    const form = list.current?.closest('form');
    const target = ready && (!open || open === 'invite');
    form
      ?.querySelector<HTMLElement>(
        target ? '[type=submit]' : `[data-step=${open}] :is(input, a, button)`,
      )
      ?.focus();
  }, [open, ready, loaded]);

  return {
    /** For the list the steps are in. */
    list,
    /** Where `step` is among them, from 1. */
    number: (step: Step) => STEPS.indexOf(step) + 1,
    progress: open ? `Step ${STEPS.indexOf(open) + 1} of ${STEPS.length}` : 'Ready to connect',
    passed: (step: Step) => passed.includes(step) && step !== open,
    open,
    ready,
    /** `step` is finished, and the next one that is not opens. */
    finish: (step: Step) => {
      const all = [...without(passed, [step]), step];
      setPassed(all);
      setOpen(STEPS.find((each) => !all.includes(each)));
    },
    /** Goes back to `step`, with it and each of `undone` to give again. */
    reopen: (step: Step, undone: readonly Step[] = []) => {
      setPassed(without(passed, [step, ...undone]));
      setOpen(step);
    },
    show: setOpen,
  };
}
