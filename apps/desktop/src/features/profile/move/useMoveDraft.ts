import { useState } from 'react';
import type { MoveChoice } from '@/lib/client/profile/moves';
import { newProfileName } from '../profileNaming';

/** No profile yet; no profile can have this name. */
export const UNCHOSEN = '?';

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
  // The empty name is a new profile. With several to choose from none is chosen for the person.
  const existing = picked ?? (others && others.length > 1 ? UNCHOSEN : (others?.[0] ?? ''));
  // This profile's own name is refused by the CLI, which says so.
  const typed = newProfileName(label, others ?? []);
  const to = existing === UNCHOSEN ? '' : existing || typed.name;
  const problem = existing ? undefined : typed.problem;
  const vaultProblem =
    vault === undefined || vault.startsWith('/')
      ? undefined
      : 'Write the whole path, starting with /.';
  const restart = () => {
    setVault(undefined);
    setWhole(false);
    setTake([]);
  };
  const complete =
    others !== undefined &&
    projects.length > 0 &&
    (existing ? to !== '' : typed.ready) &&
    !vaultProblem;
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
    vaultProblem,
    setVault,
    whole,
    setWhole,
    take,
    setTake,
    choice,
  };
}

export type MoveDraft = ReturnType<typeof useMoveDraft>;
