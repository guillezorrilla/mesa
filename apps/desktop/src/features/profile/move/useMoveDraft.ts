import { profileSlug, validProfileName } from '@mesa/core/browser';
import { useState } from 'react';
import type { MoveChoice } from '@/lib/client/moves';

/**
 * What the person has chosen so far. Another target starts its vault again, so "Copy everything" is
 * never carried over to a profile a company collects.
 */
export function useMoveDraft(chosen: string | undefined, others: readonly string[] | undefined) {
  const [projects, setProjects] = useState<string[]>(chosen ? [chosen] : []);
  const [picked, setPicked] = useState<string>();
  const [label, setLabel] = useState('');
  const [vault, setVault] = useState<string>();
  const [whole, setWhole] = useState(false);
  const [take, setTake] = useState<string[]>([]);
  // The empty name is a new profile.
  const existing = picked ?? others?.[0] ?? '';
  const to = existing || profileSlug(label);
  const problem =
    existing || !label.trim()
      ? undefined
      : !validProfileName(to)
        ? 'Use letters or digits.'
        : others?.includes(to)
          ? `A profile named ${to} is there already. Choose it above.`
          : undefined;
  const restart = () => {
    setVault(undefined);
    setWhole(false);
    setTake([]);
  };
  const complete =
    others !== undefined &&
    projects.length > 0 &&
    validProfileName(to) &&
    !problem &&
    (vault === undefined || vault.startsWith('/'));
  const choice: MoveChoice | undefined = complete
    ? { projects, to, vault, whole, take }
    : undefined;
  const choose = (names: string[]) => {
    setProjects(names);
    setTake([]);
  };
  return {
    projects,
    setProjects: choose,
    toggle: (name: string) =>
      choose(
        projects.includes(name) ? projects.filter((own) => own !== name) : [...projects, name],
      ),
    existing,
    setExisting: (name: string) => {
      setPicked(name);
      restart();
    },
    label,
    setLabel: (next: string) => {
      setLabel(next);
      restart();
    },
    to,
    problem,
    vault,
    setVault,
    whole,
    setWhole,
    take,
    setTake,
    choice,
  };
}

export type MoveDraft = ReturnType<typeof useMoveDraft>;
