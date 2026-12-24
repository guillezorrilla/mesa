import type { CloudLink, CloudPart, CloudStand } from '@mesa/core';
import { useEffect, useEffectEvent, useRef, useState } from 'react';
import { useAct } from '@/lib/calls/useAct';
import type { CloudCreate } from '@/lib/client/mesa/machines';
import { usePlace } from '@/lib/place/usePlace';
import { askMac } from '../askMac';
import type { Cloud } from './clouds';

export const PARTS = ['network', 'create', 'connect', 'install'] as const satisfies CloudPart[];

type Given = Omit<CloudCreate, 'cloud'>;

const isPart = (at: CloudStand['at'] | undefined): at is CloudPart =>
  PARTS.some((part) => part === at);

/**
 * Making a machine at a cloud: looks until there is something to choose from, then does one part after
 * the other. `first` is one that was not finished, which it goes on with.
 */
export function useCloud(
  cloud: Cloud,
  first: string | undefined,
  on: { done: (name: string) => void; stopped: () => void },
) {
  const { mac, known, refreshKnown } = usePlace();
  const { acting, act } = useAct();
  const [stand, setStand] = useState<CloudStand>();
  /** What there was to choose from when Mesa last looked. */
  const [choices, setChoices] = useState<CloudStand>();
  const [error, setError] = useState<{ message: string; why?: string; link?: CloudLink }>();
  /** The one being made. */
  const [name, setName] = useState(first);
  const [stopping, setStopping] = useState(false);
  /** A stop could not delete what was made: nothing goes on before that is done. */
  const [undeleted, setUndeleted] = useState(false);
  const stop = useRef(false);
  const left = useRef(false);

  const show = (next: CloudStand) => {
    if (next.places) setChoices(next);
    setStand(next);
  };
  const ask = async (given: Given) => {
    setError(undefined);
    const answer = await askMac(mac, 'machines.create', { ...given, cloud: cloud.id });
    // The window was closed meanwhile.
    if (left.current) return undefined;
    if (!answer.ok) setError({ message: answer.error.message });
    return answer.ok ? answer.data : undefined;
  };
  /** Whether nothing of it is left. */
  const remove = async (of: string, keepSignIn = false) => {
    setStopping(true);
    setError(undefined);
    const answer = await askMac(mac, 'machines.delete', {
      name: of,
      yes: true,
      keepSignIn,
    });
    await refreshKnown();
    stop.current = false;
    setStopping(false);
    const gone = answer.ok && answer.data.state === 'gone';
    setUndeleted(!gone);
    if (gone) return true;
    setError(answer.ok ? answer.data : { message: answer.error.message });
    return false;
  };
  /** Also when the window was closed after the press; then it does not come back by itself. */
  const halt = async (of: string) => {
    if ((await remove(of)) && !left.current) on.stopped();
  };
  const make = async (given: Given & { name: string }) => {
    let next = given;
    for (;;) {
      if (stop.current) return halt(given.name);
      const said = await ask({ ...next, yes: true });
      await refreshKnown();
      if (stop.current) continue;
      if (left.current) return;
      if (said) show(said);
      const goesOn = isPart(said?.at);
      if (goesOn) setName(given.name);
      if (said?.at === 'done') return on.done(given.name);
      if (!goesOn || said?.why || said?.needs) return;
      next = { name: given.name, goOn: true };
    }
  };
  const run = (does: () => Promise<void>) =>
    void act(async () => {
      await does();
      return undefined;
    });
  const look = (given: { signIn?: boolean } = {}) =>
    run(async () => {
      const said = await ask(given);
      if (said) show(said);
    });

  const start = useEffectEvent(() =>
    first ? run(() => make({ name: first, goOn: true })) : look(),
  );
  useEffect(() => {
    left.current = false;
    start();
    return () => {
      left.current = true;
    };
  }, []);

  const kept = known?.machines.find((machine) => machine.name === name)?.cloud?.at;
  return {
    cloud,
    stand,
    choices,
    error,
    name,
    busy: acting,
    stopping,
    undeleted,
    /** The part it is at. */
    part: isPart(stand?.at) ? stand.at : (kept ?? 'network'),
    look,
    create: (given: Given & { name: string }) => run(() => make(given)),
    /** Goes on with the one being made, with what the person gave. */
    goOn: (given: Pick<Given, 'open' | 'trust'> = {}) =>
      run(async () => {
        if (name) await make({ name, ...given, goOn: true });
      }),
    /** Signs in again, then goes on. */
    signIn: () =>
      run(async () => {
        const said = await ask({ signIn: true });
        if (!name) return;
        if (stop.current || (undeleted && said && said.at !== 'sign-in')) await halt(name);
        else if (said?.at === 'sign-in') setError(said);
        else if (said) await make({ name, goOn: true });
      }),
    /** Deletes what was made, once the part that runs has ended: nothing is left out of sight. */
    stop: () => {
      stop.current = true;
      setStopping(true);
      run(async () => {
        if (name) await halt(name);
      });
    },
    /** Takes back what was made, for another choice. */
    chooseAgain: () =>
      run(async () => {
        if (!name || !(await remove(name, true))) return;
        setName(undefined);
        const said = choices ?? (await ask({}));
        if (said) show(said);
      }),
  };
}

export type Making = ReturnType<typeof useCloud>;
