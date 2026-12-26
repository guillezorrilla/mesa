import type { SlackPerson, SlackStatus } from '@mesa/core';
import { useState } from 'react';
import { useToast, warningOf } from '@/components/status/Toast';
import { useAct } from '@/lib/calls/useAct';
import { useCall } from '@/lib/calls/useCommand';
import type { TokenName } from './TokenField';

export const APPS = 'https://api.slack.com/apps';
export const STEPS = ['create', 'app', 'delayed', 'bot', 'me', 'invite'] as const;
export type Step = (typeof STEPS)[number];
/** All that is left to give when the app is there and set up. */
const TOKENS: readonly Step[] = ['app', 'bot'];
/** After a refusal, which can be about who the person is too. */
const AGAIN: readonly Step[] = [...TOKENS, 'me'];
export const idsOf = (people: readonly SlackPerson[]) => people.map(({ id }) => id).join();

/**
 * The steps that connect Slack: the one it is at, what is given so far, and going on. The tokens are
 * read from the form as they are needed and never kept; `next` empties their inputs as it sends them.
 */
export function useSlackSetup(props: {
  slack: SlackStatus;
  onConnected: () => Promise<unknown>;
  onClose: () => void;
}) {
  const { slack } = props;
  const call = useCall();
  const toast = useToast();
  const { act, acting } = useAct();
  const [steps, setSteps] = useState<readonly Step[]>(slack.connected ? TOKENS : STEPS);
  const [at, setAt] = useState(0);
  /** The furthest step that can be opened: another answer to an earlier one closes what came of it. */
  const [reached, setReached] = useState(0);
  const step = steps[at] ?? 'app';
  const last = at === steps.length - 1;
  const [good, setGoods] = useState<Record<TokenName, boolean>>({ app: false, bot: false });
  const [me, setMe] = useState(slack.connected ? slack.me : '');
  const [people, setPeople] = useState<readonly SlackPerson[]>([]);
  const [page, setPage] = useState(APPS);
  const [failure, setFailure] = useState<string>();
  const go = (to: number) => {
    setFailure(undefined);
    setAt(to);
    setReached((last) => Math.max(last, to));
  };
  const connect = async (app: HTMLInputElement, bot: HTMLInputElement) => {
    const sent = { app: app.value.trim(), bot: bot.value.trim(), me };
    for (const token of [app, bot]) token.value = '';
    setGoods({ app: false, bot: false });
    const result = await call('slack.connect', sent);
    if (!result.ok) {
      setSteps(AGAIN);
      setAt(0);
      setReached(0);
      setFailure(`${result.error.message}. Paste both tokens again.`);
      return undefined;
    }
    await props.onConnected();
    props.onClose();
    const { team, listenerError } = result.data;
    if (listenerError) toast(`Mesa does not listen yet: ${listenerError}`);
    else toast(`Connected to ${team.name}`, 'confirmation');
    return warningOf(result.data);
  };
  const next = (form: HTMLFormElement) =>
    void act(async () => {
      const token = (name: TokenName) => form.elements.namedItem(name) as HTMLInputElement;
      setFailure(undefined);
      if (last) return connect(token('app'), token('bot'));
      if (step === 'app') {
        // It names its app, so the next steps can open that app's own pages.
        const app = /^xapp-\d+-(A[A-Z0-9]+)-/.exec(token('app').value.trim())?.[1];
        setPage(app ? `${APPS}/${encodeURIComponent(app)}` : APPS);
      }
      if (step === 'bot') {
        // It says who is in the workspace, so the person only picks a name.
        const found = await call('slack.people', { bot: token('bot').value.trim() });
        if (!found.ok && found.error.code === 'usage') {
          setFailure(`${found.error.message}. Copy it again.`);
          return undefined;
        }
        const listed = found.ok ? found.data : [];
        // Another workspace's token: who they were in the last one is no one here.
        if (idsOf(listed) !== idsOf(people) && !listed.some(({ id }) => id === me)) setMe('');
        setPeople(listed);
      }
      go(at + 1);
      return undefined;
    });

  const given = step === 'app' || step === 'bot' ? good[step] : step !== 'me' || me !== '';
  const setGood = (name: TokenName, is: boolean) => {
    setGoods((now) => ({ ...now, [name]: is }));
    setReached(at);
  };
  return {
    steps,
    at,
    reached,
    step,
    last,
    given,
    setGood,
    me,
    setMe: (id: string) => {
      setMe(id);
      if (!id) setReached(at);
    },
    people,
    page,
    failure,
    acting,
    go,
    next,
  };
}
