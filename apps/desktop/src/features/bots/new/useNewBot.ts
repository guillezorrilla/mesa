import type { BotSuggestion, BotTemplate, BotTemplates, ProjectRow } from '@mesa/core';
import { GENERAL_PROJECT, type MonitorSource, monitorSources } from '@mesa/core/browser';
import { useState } from 'react';
import { sourcesReady } from '@/features/automations/rules/monitors/sources';
import { useCommand, useCommandWhen, useOptional, useRun } from '@/lib/calls/useCommand';
import { DEFAULT_AVATAR } from '../avatar/avatarId';
import { botLabel, botName, freeTitle, nameFromGoal } from '../botName';
import type { Bots } from '../useBots';
import { useCompanyBots } from './company/useCompanyBots';

/** The template the bots tour opens New bot on. */
const GUIDED = 'pr-review';
const ADVISOR = 'advisor';
const watchesTickets = (id: string) => id === 'ticket-triage' || id === 'bug-investigation';

/** What New bot can start from: an empty bot, a look at the sessions, the company's bots, or a template, a suggestion or a company bot by its id. */
export type Choice =
  | { kind: 'scratch' | 'sessions' | 'company' }
  | { kind: 'template' | 'suggestion' | 'company-bot'; id: string };
/** What the person changed of what a choice fills in. */
type Draft = {
  name?: string;
  goal?: string;
  avatar?: string;
  on?: readonly string[];
  /** An advisor's Advises, as `mesa bots set` takes it. */
  advises?: string | null;
  advisorMode?: BotTemplate['advisorMode'];
  view?: string;
  watch?: string;
  sources?: MonitorSource[];
  schedules?: Record<string, string>;
  updateTickets?: boolean;
  overview?: boolean;
};

/**
 * What a template's bot is for, on from the start: without it the bot only answers. With a need
 * missing, only what waits for it: a timed rule would run, and spend, with nothing to read.
 */
const itsWork = ({ rules, available }: BotTemplate) =>
  rules
    .filter(
      ({ checkIn, when, optional }) => !optional && !checkIn && (available || when !== 'cron'),
    )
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
    props.template
      ? { kind: 'template', id: props.template }
      : props.guided
        ? undefined
        : { kind: 'scratch' },
  );
  const [chosen, setProject] = useState<string>();
  const [templates, setTemplates] = useState<BotTemplates>();
  /** Where the first choice was, kept once it is changed, for that choice alone. */
  const [held, setHeld] = useState<{ key: string; project: string }>();
  const [picks, setOthers] = useState<readonly string[]>([]);
  const [drafts, setDrafts] = useState<Readonly<Record<string, Draft>>>({});
  const view = picked?.kind === 'template' ? drafts[keyOf(picked)]?.view : undefined;
  const known = templates?.templates ?? props.bots.catalog ?? [];
  const firstProject = props.projects?.find((row) => row.exists)?.name;
  // Most templates work on a project, so with none in view they start on the first one.
  const project =
    chosen ??
    (picked && held?.key === keyOf(picked) ? held.project : undefined) ??
    (picked?.kind === 'template' && known.find(({ id }) => id === picked.id)?.general
      ? GENERAL_PROJECT
      : props.project) ??
    props.guided?.connected ??
    (picked?.kind === 'scratch' ||
    (picked?.kind === 'template' && (picked.id === ADVISOR || watchesTickets(picked.id)))
      ? undefined
      : firstProject) ??
    GENERAL_PROJECT;
  // From scratch in no project, the list says what each template would have where it starts.
  const where =
    picked?.kind === 'scratch' && !chosen && project === GENERAL_PROJECT ? firstProject : project;
  const read = useOptional('bots.templates', {
    view: view || undefined,
    project: where === GENERAL_PROJECT ? undefined : where,
  });
  // Another project's answer takes a moment: the list stays meanwhile.
  if (read.data && read.data !== templates) setTemplates(read.data);

  const listed = templates?.templates ?? [];
  const look = useLook();
  const suggestions = look.data?.suggestions ?? [];
  const choose = (next: Choice) => {
    setPicked(next);
    // A suggestion works where its sessions did.
    const from = next.kind === 'suggestion' && suggestions.find(({ id }) => id === next.id);
    if (from) setProject(from.project ?? GENERAL_PROJECT);
  };
  const first =
    listed.find(({ id }) => id === GUIDED) ??
    listed.find(({ available }) => available) ??
    listed[0];
  // Another look can replace the suggestion that is open: back to what it found.
  const replaced = picked?.kind === 'suggestion' && !suggestions.some(({ id }) => id === picked.id);
  const choice: Choice | undefined =
    (replaced ? { kind: 'sessions' } : picked) ??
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

  const monitors = template?.rules.filter((rule) => rule.monitor);
  const monitor = monitors?.length === 1 ? monitors[0]?.monitor : undefined;
  const draft = (choice && drafts[keyOf(choice)]) ?? {};
  const sources = draft.sources ?? (monitor ? monitorSources(monitor) : []);
  const advisor = choice?.kind === 'template' && template?.id === ADVISOR;
  const general = project === GENERAL_PROJECT;
  const advises =
    draft.advises === undefined || draft.advises === 'this'
      ? general
        ? null
        : 'this'
      : draft.advises;
  const tickets = choice?.kind === 'template' && watchesTickets(choice.id);
  const views = useCommandWhen(tickets, 'tickets.views');
  const later = !!template && !template.available && (!general || !!view);
  const blocked = (rule: BotTemplate['rules'][number]) =>
    later && rule.when === 'cron' && !rule.checkIn;
  const selected = draft.on ?? (template ? itsWork(template) : []);
  const taken = (props.bots.bots ?? []).map((bot) => bot.name);
  const item = choice?.kind === 'company-bot' ? choice.id : undefined;
  const title = template?.name ?? (item && botLabel(item));
  const typed = draft.name ?? (title ? freeTitle(title, taken) : '');
  const goal = draft.goal ?? template?.goals[0]?.text ?? '';
  const name = typed.trim() || title ? botName(typed) : nameFromGoal(goal, taken);
  const own = useFreshAvatar();
  const company = useCompanyBots({
    item,
    name,
    project: project === GENERAL_PROJECT ? undefined : project,
  });
  const wrong = !name
    ? 'Use at least one letter or digit.'
    : taken.includes(name)
      ? `There is a bot named ${name} already.`
      : undefined;
  return {
    templates: known,
    checking: !read.data && !read.error,
    broken: templates?.broken ?? [],
    look,
    suggestions,
    choice,
    template,
    suggestion,
    company,
    /** The company bot that is open, by its name in the library. */
    item,
    project,
    setProject,
    /** The other projects it works on, for a start that can have them. */
    others:
      // An advisor's are those it advises.
      !general && !advisor && (choice?.kind === 'scratch' || choice?.kind === 'template')
        ? picks.filter((name) => name !== project)
        : undefined,
    setOthers,
    choose,
    /** The name as it is in its field, and the slug it gives. */
    typed,
    name,
    goal,
    /** The avatar the person picked or the template has; else the one the dialog opened with. */
    chosenAvatar: draft.avatar ?? template?.avatar ?? own,
    avatar: draft.avatar ?? template?.avatar ?? own ?? DEFAULT_AVATAR,
    /** The rules switched on. */
    on: (template?.rules ?? [])
      .filter((rule) => selected.includes(rule.name) && !blocked(rule))
      .map((rule) => rule.name),
    blocked,
    views,
    view,
    watch: draft.watch ?? '',
    monitor,
    sources,
    schedules: draft.schedules ?? {},
    updateTickets: draft.updateTickets ?? false,
    overview: !!template?.overview && !!draft.overview,
    dirty: Object.keys(drafts).length > 0,
    tickets,
    reading: choice?.kind === 'template' && !read.data,
    failure: read.error,
    retry: read.refresh,
    /** What an advisor advises; its project, as the template makes it, until changed. */
    advises,
    advisor,
    advisorMode: advisor ? (draft.advisorMode ?? template?.advisorMode) : undefined,
    wrong,
    /** Something it needs is missing, but can be connected once the bot is there. */
    later,
    ready:
      (item
        ? company.ready
        : (choice?.kind === 'scratch' ||
            (!!template &&
              (template.available || later) &&
              (choice?.kind !== 'template' || (!!read.data && !read.error)) &&
              (!monitor || sourcesReady(sources)) &&
              (!advisor || advises !== null) &&
              (!tickets || !general || !!view) &&
              (!view || views.data?.some((v) => v.name === view)))) &&
          !!goal.trim()) && !wrong,
    edit: (change: Draft) => {
      if (!choice) return;
      if (!picked) {
        setPicked(choice);
        setHeld({ key: keyOf(choice), project });
      }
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
 * when another start is chosen meanwhile.
 */
function useLook() {
  const run = useRun();
  const { data, error, refresh, mutate } = useCommand('bots.suggestions');
  const [looking, setLooking] = useState(false);
  const [nothing, setNothing] = useState(false);
  return {
    data,
    error,
    refresh,
    looking,
    /** The last look found no work that repeats. */
    nothing,
    start: async () => {
      setNothing(false);
      setLooking(true);
      const found = await run('bots.suggest');
      setLooking(false);
      if (!found) return;
      mutate(() => found);
      setNothing(!found.suggestions.length);
    },
  };
}

/** An avatar no other bot has, picked once so it stays while the name and goal are typed; none until the CLI answers. */
function useFreshAvatar() {
  const [seed] = useState(() => `bot-${Math.random().toString(36).slice(2, 10)}`);
  return useCommand('bots.avatars', { name: seed }).data?.pick ?? undefined;
}
