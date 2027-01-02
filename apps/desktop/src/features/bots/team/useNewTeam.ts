import type { ProjectRow } from '@mesa/core';
import { GENERAL_PROJECT } from '@mesa/core/browser';
import { useState } from 'react';
import type { RunsWith } from '@/features/models/modelItems';
import { useCommandWhen } from '@/lib/calls/useCommand';
import type { NewTeam } from '@/lib/client/bots/team';
import { useDebouncedValue } from '@/lib/time/useDebouncedValue';
import { botName, freeTitle } from '../botName';
import type { Bots } from '../useBots';

/** How a team's spending is held: not at all, as one budget, or as one of each bot's own. */
export type Limit = 'none' | 'shared' | 'split';

const TITLES = { dev: 'Dev team', small: 'Small team' } as const;

/** A new team as the person fills it in, and what Mesa would make of it. */
export function useNewTeam(props: {
  bots: Bots;
  projects: readonly ProjectRow[] | undefined;
  project?: string;
}) {
  const [kind, setKind] = useState<NewTeam['kind']>('dev');
  const [typed, setName] = useState<string>();
  const [picked, setProject] = useState(props.project);
  const [without, setWithout] = useState<readonly string[]>([]);
  const [names, setNames] = useState<Readonly<Record<string, string>>>({});
  const [agents, setAgents] = useState<Readonly<Record<string, RunsWith>>>({});
  const [dollars, setDollars] = useState('50');
  const [limit, setLimit] = useState<Limit>('shared');
  const groups = props.bots.groups.map(({ name }) => name);
  const there = props.projects?.filter((row) => row.exists) ?? [];
  const project = there.find((row) => row.name === picked)?.name ?? GENERAL_PROJECT;
  const name = typed ?? freeTitle(TITLES[kind], groups.map(botName));
  const budget = limit === 'none' ? 0 : Number(dollars);
  const slugs = Object.entries(names).flatMap(([role, text]) =>
    botName(text) && !without.includes(role) ? [[role, botName(text)] as const] : [],
  );
  const taken = groups.some((each) => each.toLowerCase() === name.trim().toLowerCase());
  const twice = new Set(slugs.map(([, slug]) => slug)).size < slugs.length;
  const problem = taken
    ? `There is a group named ${name.trim()} already`
    : twice
      ? 'Two bots cannot have the same name'
      : undefined;
  const ready = !problem && !!name.trim() && (limit === 'none' || budget > 0);
  const team: NewTeam = {
    name: name.trim(),
    kind,
    project,
    without,
    names: Object.fromEntries(slugs),
    agents: Object.fromEntries(Object.entries(agents).filter(([role]) => !without.includes(role))),
    budget,
    shared: limit === 'shared',
  };
  // One string, so that typing waits and nothing else makes it another.
  const asked = JSON.stringify(team);
  const settled = useDebouncedValue(asked);
  const read = useCommandWhen(ready, 'bots.teamPlan', JSON.parse(settled) as NewTeam);
  const [last, setLast] = useState(read.data);
  // Each change is another question: the rows stay while it is answered.
  if (read.data && read.data !== last) setLast(read.data);
  return {
    team,
    name,
    plan: last,
    problem,
    /** The plan is of what the fields say now, and every bot of it can be made. */
    ready:
      ready &&
      settled === asked &&
      !!read.data &&
      !read.error &&
      read.data.members.every((member) => !member.problem),
    dollars,
    limit,
    names,
    picked: agents,
    setName,
    setProject,
    setDollars,
    setLimit,
    setKind: (next: NewTeam['kind']) => {
      setKind(next);
      setWithout([]);
      setNames({});
      setAgents({});
    },
    runOn: (role: string, runsWith: RunsWith) => setAgents({ ...agents, [role]: runsWith }),
    rename: (role: string, text: string) => setNames({ ...names, [role]: text }),
    leaveOut: (role: string) => setWithout([...without, role]),
    putBack: (role: string) => setWithout(without.filter((each) => each !== role)),
  };
}
