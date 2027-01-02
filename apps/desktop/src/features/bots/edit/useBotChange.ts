import type { BotDetail } from '@mesa/core';
import { useEffect, useRef, useState } from 'react';
import { useToast, warningOf } from '@/components/status/Toast';
import { useCall, useRun } from '@/lib/calls/useCommand';
import type { BotChange } from '@/lib/client/bots/bots';
import { checksWord } from '../advisor/advisors';
import { botLabel, botName } from '../botName';

/** A bot's fields as the words `mesa bots set` takes, an empty one for what it does not have. */
const wordsOf = (bot: BotDetail) => ({
  name: bot.name,
  avatar: bot.avatar,
  purpose: bot.purpose,
  project: bot.project ?? '',
  otherProjects: (bot.otherProjects ?? []).join(','),
  onlyProjects: String(bot.onlyProjects ?? false),
  agent: bot.agent as string,
  model: bot.model ?? '',
  effort: bot.effort ?? '',
  permissionMode: bot.permissionMode as string,
  usesWorkers: String(bot.usesWorkers),
  workerModel: bot.workerModel ?? '',
  workerEffort: bot.workerEffort ?? '',
  maxWorkers: String(bot.maxWorkers),
  budgetUsdPerWeek: String(bot.budgetUsdPerWeek),
  staleDays: String(bot.staleDays),
  skills: bot.skills.join(','),
  branchPrefix: bot.branchPrefix,
  showInSessions: String(bot.showInSessions),
  muted: String(bot.muted),
  notices: bot.notices.join(',') || 'none',
  overview: String(bot.overview),
  passTo: bot.passTo.join(','),
  advisorMode: bot.advisorMode ?? ('' as const),
  advisorLines: bot.advisorLines ? String(bot.advisorLines) : '',
  advisor: bot.advisor ?? '',
  advisorChecks: checksWord(bot.advisorChecks),
  advises: (bot.advises ?? []).join(','),
});
type SavedWords = ReturnType<typeof wordsOf>;
/** No `advises` is a choice of projects with none picked yet, which is not saved. */
type BotWords = Omit<SavedWords, 'advises'> & { advises: string | null };
type Draft = Partial<BotWords>;

const changeOf = (base: SavedWords, draft: Draft): BotChange =>
  (Object.keys(draft) as (keyof BotWords)[])
    .map((key) => {
      const word = draft[key] ?? '';
      return [key, key === 'name' ? botName(word) : word.trim()] as const;
    })
    .filter(([key, word]) => word !== base[key].trim());

/**
 * The settings of `bot`, each saved by itself as it is changed: what they are with the changes on
 * their way, why the last one cannot be, which one waits for the person's yes because it lets the
 * bot do more unasked, and which wait for its next session. `mesa bots set --check` owns these rules.
 */
export function useBotChange(bot: BotDetail, onSaved: (name: string) => Promise<unknown>) {
  const call = useCall();
  const run = useRun();
  const toast = useToast();
  const [draft, setDraft] = useState<Draft>({});
  /** The change that waits for a yes. */
  const [held, setHeld] = useState<{ draft: Draft; widens: readonly string[] }>();
  const [refused, setRefused] = useState<string>();
  const [waiting, setWaiting] = useState<readonly string[]>([]);
  /** Saves run one after the other, each from what the one before it left saved. */
  const line = useRef({
    turn: 0,
    /** The last change of each setting, by its turn. */
    newest: new Map<string, number>(),
    running: 0,
    base: wordsOf(bot),
    tail: Promise.resolve(),
  });
  const gone = useRef(false);
  useEffect(() => {
    gone.current = false;
    return () => {
      gone.current = true;
    };
  }, []);
  /** Shows what is saved for the settings of `next` again, but for one changed since `turn`. */
  const settle = (next: Draft, turn: number) =>
    setDraft((all) => {
      const { newest } = line.current;
      const done = (key: string) => key in next && newest.get(key) === turn;
      return Object.fromEntries(Object.entries(all).filter(([key]) => !done(key)));
    });
  const send = async (next: Draft, agreed: boolean, turn: number) => {
    const queue = line.current;
    const passed = () => Object.keys(next).every((key) => queue.newest.get(key) !== turn);
    if (passed()) return;
    const change = changeOf(queue.base, next);
    if (!change.length) return settle(next, turn);
    const { name } = queue.base;
    if (!agreed) {
      const check = await call('bots.check', { name, change });
      if (passed()) return;
      if (!check.ok) {
        settle(next, turn);
        setRefused(check.error.message);
        // Its page was left meanwhile, so nobody would see why.
        if (gone.current) toast(`${botLabel(name)}: ${check.error.message}`);
        return;
      }
      const { widens } = check.data;
      if (widens.length)
        return setHeld((other) => ({
          draft: { ...other?.draft, ...next },
          widens: [...(other?.widens ?? []), ...widens],
        }));
    }
    const saved = await run('bots.set', { name, change, widen: agreed || undefined });
    if (saved) {
      queue.base = { ...queue.base, ...Object.fromEntries(change) };
      const later = saved.changes.filter(({ applies }) => applies === 'next-session');
      setWaiting((all) => [...all, ...later.map(({ key }) => key)]);
      const warning = warningOf(saved);
      if (warning) toast(warning.text, warning.tone);
      const kept = saved.changes.find(({ unchanged }) => unchanged?.length)?.unchanged?.length;
      if (kept)
        toast(
          `${kept} running ${kept === 1 ? 'session keeps its' : 'sessions keep their'} permission mode until stopped.`,
        );
      if (saved.stopped?.length)
        toast(`For another project, so no longer run: ${saved.stopped.join(', ')}.`);
      await onSaved(queue.base.name);
    }
    settle(next, turn);
  };
  const save = (next: Draft, agreed = false) => {
    const queue = line.current;
    // With none on its way, what is saved is what was read last.
    if (!queue.running) queue.base = wordsOf(bot);
    const turn = ++queue.turn;
    for (const key of Object.keys(next)) queue.newest.set(key, turn);
    setDraft((all) => ({ ...all, ...next }));
    setRefused(undefined);
    // Nothing is chosen yet, so there is nothing to save.
    if (next.advises === null) return;
    queue.running++;
    queue.tail = queue.tail
      .then(() => send(next, agreed, turn))
      .finally(() => {
        queue.running--;
      });
  };
  const words: BotWords = { ...wordsOf(bot), ...draft };
  return {
    words,
    /** Saves `next`, once the person agreed when it widens the bot. */
    edit: (next: Draft) => {
      if (held && Object.keys(next).some((key) => key in held.draft)) setHeld(undefined);
      save({
        ...next,
        ...(next.project === '' && words.advises === 'this' ? { advises: words.project } : {}),
      });
    },
    agree: () => {
      if (held) save(held.draft, true);
      setHeld(undefined);
    },
    /** Lets go of the change that was not agreed to. */
    cancel: () => {
      setDraft((all) =>
        Object.fromEntries(Object.entries(all).filter(([key]) => !(key in (held?.draft ?? {})))),
      );
      setHeld(undefined);
    },
    widens: (key: string) => held?.widens.includes(key) ?? false,
    refused,
    /** The text that was refused was put back. */
    forgive: () => setRefused(undefined),
    waits: (...keys: string[]) => keys.some((key) => waiting.includes(key)),
  };
}
export type BotDraft = ReturnType<typeof useBotChange>;
