import type { BotSuggestion, BotTemplate, ProjectRow } from '@mesa/core';
import { counted, GENERAL_PROJECT } from '@mesa/core/browser';
import { useEffect, useRef, useState } from 'react';
import { runSteps, type StartStep } from '@/lib/runSteps';
import { useCommand, useOptional, useRun } from '@/lib/useCommand';
import { DEFAULT_AVATAR } from '../avatar/avatarId';
import { botName, freeTitle, nameFromGoal } from '../botName';
import type { Bots } from '../useBots';

/** The template New bot opens on when none is asked for, and the one the bots tour opens it on. */
const FIRST = 'ci-failures';
const GUIDED = 'pr-review';

/** What New bot can start from: an empty bot, a look at the sessions, a template or a suggestion by its id. */
export type Choice =
  | { kind: 'scratch' | 'sessions' }
  | { kind: 'template' | 'suggestion'; id: string };
/** What the person changed of what a choice fills in. */
type Draft = { name?: string; goal?: string; avatar?: string; on?: readonly string[] };

/**
 * What a template's bot is for, on from the start: without it the bot only answers. With a need
 * missing, only what waits for it: a timed rule would run, and spend, with nothing to read.
 */
const itsWork = ({ rules, available }: BotTemplate) =>
  rules
    .filter(({ checkIn, when }) => !checkIn && (available || when !== 'cron'))
    .map(({ name }) => name);

const keyOf = (choice: Choice) => ('id' in choice ? `${choice.kind} ${choice.id}` : choice.kind);

/**
 * New bot's state: the templates and suggestions there are for `project`, the one chosen, and the
 * bot it gives with the person's changes, which each choice keeps while the dialog is open.
 */
export function useNewBot(props: {
  bots: Bots;
  projects: readonly ProjectRow[] | undefined;
  template?: string;
  project?: string;
  /**
   * In the bots tour: opens on a template even when what it needs is not connected yet; in `connected`, a project on GitHub or Bitbucket, if any.
   */
  guided?: { connected?: string };
}) {
  const [picked, setPicked] = useState<Choice | undefined>(
    props.template ? { kind: 'template', id: props.template } : undefined,
  );
  const [chosen, setProject] = useState(props.project);
  // Most templates work on a project, so with none in view they start on the first one.
  const project =
    chosen ??
    props.guided?.connected ??
    (picked?.kind === 'scratch' ? undefined : props.projects?.[0]?.name) ??
    GENERAL_PROJECT;
  const read = useOptional('bots.templates', {
    project: project === GENERAL_PROJECT ? undefined : project,
  });
  // Another project's answer takes a moment: the list stays meanwhile.
  const [templates, setTemplates] = useState(read.data);
  if (read.data && read.data !== templates) setTemplates(read.data);
  const [drafts, setDrafts] = useState<Readonly<Record<string, Draft>>>({});

  const listed = templates?.templates ?? [];
  const choose = (next: Choice, among: readonly BotSuggestion[]) => {
    setPicked(next);
    // A suggestion works where its sessions did.
    const from = next.kind === 'suggestion' && among.find(({ id }) => id === next.id);
    if (from) setProject(from.project ?? GENERAL_PROJECT);
  };
  const look = useLook((found) => {
    const [first] = found;
    if (first) choose({ kind: 'suggestion', id: first.id }, found);
  }, picked?.kind === 'sessions');
  const suggestions = look.data?.suggestions ?? [];
  const first =
    (props.guided && listed.find(({ id }) => id === GUIDED)) ??
    listed.find(({ id, available }) => id === FIRST && available) ??
    listed.find(({ available }) => available) ??
    (props.guided && listed[0]);
  const choice: Choice | undefined =
    picked ??
    (first
      ? { kind: 'template', id: first.id }
      : templates || read.error
        ? { kind: 'scratch' }
        : undefined);
  const suggestion =
    choice?.kind === 'suggestion' ? suggestions.find(({ id }) => id === choice.id) : undefined;
  const template =
    suggestion?.template ??
    (choice?.kind === 'template' ? listed.find(({ id }) => id === choice.id) : undefined);

  const draft = (choice && drafts[keyOf(choice)]) ?? {};
  const taken = (props.bots.bots ?? []).map((bot) => bot.name);
  const typed = draft.name ?? (template ? freeTitle(template.name, taken) : '');
  const goal = draft.goal ?? template?.goals[0]?.text ?? '';
  const name = typed.trim() || template ? botName(typed) : nameFromGoal(goal, taken);
  const own = useFreshAvatar();
  const wrong = !name
    ? 'Use at least one letter or digit.'
    : taken.includes(name)
      ? `There is a bot named ${name} already.`
      : undefined;
  return {
    templates: listed,
    broken: templates?.broken ?? [],
    look,
    suggestions,
    choice,
    template,
    suggestion,
    project,
    setProject,
    choose: (next: Choice) => choose(next, suggestions),
    /** The name as it is in its field, and the slug it gives. */
    typed,
    name,
    goal,
    /** The avatar the person picked or the template has; else the one the dialog opened with. */
    chosenAvatar: draft.avatar ?? template?.avatar ?? own,
    avatar: draft.avatar ?? template?.avatar ?? own ?? DEFAULT_AVATAR,
    /** The rules switched on. */
    on: draft.on ?? (template ? itsWork(template) : []),
    wrong,
    /** Something it needs is missing, but can be connected once the bot is there. */
    later: !!template && !template.available && project !== GENERAL_PROJECT,
    ready:
      (choice?.kind === 'scratch' ||
        (!!template && (template.available || project !== GENERAL_PROJECT))) &&
      !!goal.trim() &&
      !wrong,
    edit: (change: Draft) => {
      if (!choice) return;
      const key = keyOf(choice);
      setDrafts((all) => ({ ...all, [key]: { ...all[key], ...change } }));
    },
  };
}
export type NewBot = ReturnType<typeof useNewBot>;
/** What a chosen template or suggestion fills the panel with. */
export type Start = { template: BotTemplate; suggestion?: BotSuggestion };

/**
 * The suggestions that wait and what a look at the sessions would read; `start` looks, and goes on
 * when another start is chosen meanwhile. `onFound` is told only while `shown`.
 */
function useLook(onFound: (found: readonly BotSuggestion[]) => void, shown: boolean) {
  const run = useRun();
  const { data, error, refresh, mutate } = useCommand('bots.suggestions');
  const [steps, setSteps] = useState<StartStep[]>();
  const [nothing, setNothing] = useState(false);
  const latest = useRef({ onFound, shown });
  useEffect(() => {
    latest.current = { onFound, shown };
  });
  const read = async () => {
    const found = await run('bots.suggest');
    if (!found) return false;
    mutate(() => found);
    setNothing(!found.suggestions.length);
    if (latest.current.shown) latest.current.onFound(found.suggestions);
    return true;
  };
  return {
    data,
    error,
    refresh,
    steps,
    /** The last look found no work that repeats. */
    nothing,
    back: () => setSteps(undefined),
    start: async () => {
      setNothing(false);
      const label = `Reading the goals of ${counted(data?.sessions ?? 0, 'session')}`;
      if (await runSteps([{ label, run: read }], setSteps)) setSteps(undefined);
    },
  };
}

/** An avatar no other bot has, picked once so it stays while the name and goal are typed; none until the CLI answers. */
function useFreshAvatar() {
  const [seed] = useState(() => `bot-${Math.random().toString(36).slice(2, 10)}`);
  return useCommand('bots.avatars', { name: seed }).data?.pick ?? undefined;
}
