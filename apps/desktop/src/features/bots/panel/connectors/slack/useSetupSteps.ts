import { useEffect, useRef, useState } from 'react';

const STEPS = ['create', 'app', 'bot', 'me', 'invite'] as const;
export type Step = (typeof STEPS)[number];
type Steps = ReadonlySet<Step>;

const changed = (all: Steps, step: Step, is: boolean): Steps =>
  new Set(STEPS.filter((each) => (each === step ? is : all.has(each))));

/**
 * The steps of Slack's setup: which are done, which are folded, and which has the focus. `again`
 * when Slack was connected before; `linked` once the first step has its link to focus.
 */
export function useSetupSteps({ again, linked }: { again: boolean; linked: boolean }) {
  // Again, its app is there, the person is known and it is in its channels.
  const before: readonly Step[] = again ? ['create', 'me', 'invite'] : [];
  const [done, setDone] = useState<Steps>(new Set(before));
  const [folded, setFolded] = useState<Steps>(new Set(before));
  // An object, so the same step can be focused twice.
  const [focus, setFocus] = useState<{ step: Step | 'submit' }>({ step: again ? 'app' : 'create' });
  const list = useRef<HTMLOListElement>(null);
  useEffect(() => {
    // Until it is read, there is no link to focus.
    if (focus.step === 'create' && !linked) return;
    const form = list.current?.closest('form');
    form
      ?.querySelector<HTMLElement>(
        focus.step === 'submit'
          ? '[type=submit]'
          : `[data-step=${focus.step}] :is(input, a, button)`,
      )
      ?.focus();
  }, [focus, linked]);

  const mark = (step: Step, is: boolean) => setDone((all) => changed(all, step, is));
  const fold = (step: Step, is: boolean) => setFolded((all) => changed(all, step, is));
  return {
    /** For the list the steps are in. */
    list,
    /** Where `step` is among them, from 1. */
    number: (step: Step) => STEPS.indexOf(step) + 1,
    progress: `${done.size} of ${STEPS.length} done`,
    done,
    folded,
    ready: done.has('app') && done.has('bot') && done.has('me'),
    mark,
    fold,
    /** `step` is finished: it folds, and the next one that is not gets the focus. */
    finish: (step: Step) => {
      mark(step, true);
      fold(step, true);
      const next = STEPS.find((each) => each !== step && each !== 'invite' && !done.has(each));
      setFocus({ step: next ?? 'submit' });
    },
    /** Opens `step` with the focus. */
    open: (step: Step) => {
      fold(step, false);
      setFocus({ step });
    },
  };
}
