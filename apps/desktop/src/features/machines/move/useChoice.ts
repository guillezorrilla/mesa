import type { MachineMovePart } from '@mesa/core';
import { useEffect, useState } from 'react';
import type { MachineMoveChoice } from '@/lib/client/mesa/machineMoves';
import { usePlace } from '@/lib/place/usePlace';
import { askMac } from '../askMac';
import { PARTS } from './moveText';

const flip = <T>(list: readonly T[], one: T, on: boolean) =>
  on ? [...list, one] : list.filter((each) => each !== one);

/** What goes to a machine: every project and part of this Mac, less what the person leaves out. */
export function useChoice() {
  const { mac } = usePlace();
  const [read, setRead] = useState<{ all: string[]; error?: string }>();
  /** Those left out, so all that is there goes until the person says otherwise. */
  const [left, setLeft] = useState<readonly string[]>([]);
  const [without, setWithout] = useState<readonly MachineMovePart[]>([]);
  useEffect(() => {
    void askMac(mac, 'projects.list').then((answer) =>
      setRead(
        answer.ok
          ? { all: answer.data.map(({ name }) => name) }
          : { all: [], error: answer.error.message },
      ),
    );
  }, [mac]);
  const all = read?.all ?? [];
  const projects = all.filter((name) => !left.includes(name));
  const choice: MachineMoveChoice = { projects, without, take: [] };
  return {
    choice,
    all,
    error: read?.error,
    whole: projects.length === all.length && !without.length,
    /** Known, and something goes. */
    ready: !!read && !read.error && (projects.length > 0 || without.length < PARTS.length),
    setAll: (on: boolean) => setLeft(on ? [] : all),
    setProject: (name: string, on: boolean) => setLeft(flip(left, name, !on)),
    setPart: (part: MachineMovePart, on: boolean) => setWithout(flip(without, part, !on)),
  };
}
