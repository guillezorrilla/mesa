import type { MachineMovePlan } from '@mesa/core';
import { useRef, useState } from 'react';
import type { MachineMoveChoice } from '@/lib/client/mesa/machineMoves';
import { usePlace } from '@/lib/place/usePlace';
import { askMac } from '../askMac';

/** Where a copy stands before and after its files go; the files themselves are `useMachineMove`'s. */
export type CopyState =
  | { at: 'check' }
  /** It cannot go as it is: `message` says why. */
  | { at: 'stopped'; message: string }
  /** Files that may hold keys wait for the person. */
  | { at: 'asks'; plan: MachineMovePlan }
  | { at: 'copy'; plan: MachineMovePlan; take: string[] };

/** Checks what goes, asks what only the person decides, and copies: one press for all of it. */
export function useCopy(props: {
  name: string;
  copy: (choice: MachineMoveChoice) => Promise<boolean>;
  onCopied: () => void;
}) {
  const { name, copy, onCopied } = props;
  const { mac } = usePlace();
  const [state, setState] = useState<CopyState>();
  /** The choice it copies. */
  const [choice, setChoice] = useState<MachineMoveChoice>();
  /** Counts the starts and stops: a check that was stopped meanwhile leads to nothing. */
  const turn = useRef(0);
  const send = async (whole: MachineMoveChoice, plan: MachineMovePlan, take: string[]) => {
    setState({ at: 'copy', plan, take });
    if (await copy({ ...whole, take })) onCopied();
  };
  const start = async (whole: MachineMoveChoice) => {
    turn.current += 1;
    const mine = turn.current;
    setChoice(whole);
    setState({ at: 'check' });
    const answer = await askMac(mac, 'machines.moves.plan', { name, ...whole, take: [] });
    if (mine !== turn.current) return;
    const stop = (message: string) => setState({ at: 'stopped', message });
    if (!answer.ok) return stop(answer.error.message);
    const plan = answer.data;
    if (!plan.fits)
      return stop(
        `${name} has no room for all of it. Leave a project out, or try again after you make room.`,
      );
    if (!plan.goes.length && plan.vault.state !== 'goes' && !plan.asks.length)
      return stop(`Nothing of what you chose can go. ${name} may have it already.`);
    if (plan.asks.length) return setState({ at: 'asks', plan });
    return send(whole, plan, []);
  };
  return {
    state,
    choice,
    start: (whole: MachineMoveChoice) => void start(whole),
    /** Goes on with those of the asked files that go too, by their key. */
    decide: (take: string[]) => {
      if (state?.at === 'asks' && choice) void send(choice, state.plan, take);
    },
    /** From the step that failed. */
    again: () => {
      if (!choice) return;
      if (state?.at === 'copy') void send(choice, state.plan, state.take);
      else void start(choice);
    },
    leave: () => {
      turn.current += 1;
      setState(undefined);
    },
  };
}
