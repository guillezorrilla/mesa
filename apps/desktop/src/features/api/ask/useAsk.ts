import type { ProjectRow, TreeRow } from '@mesa/core';
import {
  type ApiAsk,
  type ApiAsked,
  type ApiRequest,
  type ApiResponse,
  GENERAL_PROJECT,
} from '@mesa/core/browser';
import { useEffect, useState } from 'react';
import { warningOf } from '@/components/status/Toast';
import { useAgentOf } from '@/features/models/useDefaultAgent';
import { useAct } from '@/lib/calls/useAct';
import { useCall } from '@/lib/calls/useCommand';
import { type Change, changeTurn, type Thread } from './threads';

export type AskProps = {
  thread: Thread;
  change: Change;
  /** The project and worktree the collection was drafted from. */
  source?: { project: string; checkout?: string };
  projects: ProjectRow[];
  sessions: readonly TreeRow[];
  request?: ApiRequest;
  response?: ApiResponse;
  error?: string;
};

/** The newest answer to `turn`: the kept one, else the session's last reply once it is a new one. */
export const answerOf = (turn: Thread['conversations'][number]['turns'][number], row?: TreeRow) => {
  if (turn.reply) return turn.reply;
  const last = row?.managed ? row.lastReply : undefined;
  return last && last.at !== turn.after ? last.text : undefined;
};

/** The question being written: its exact sanitized context, and the session it goes to. */
export function useAsk(props: AskProps) {
  const { thread, change, source, sessions, request, response, error } = props;
  const call = useCall();
  const { act, acting } = useAct();
  const [refused, setRefused] = useState<string>();
  const [read, setRead] = useState<{ at: string; data?: ApiAsked; error?: string }>();

  const active = thread.conversations.find((each) => each.session === thread.active);
  const projects = props.projects.filter((p) => !p.hidden);
  const linked = projects.find((p) => p.name === source?.project)?.name;
  const project = active?.project ?? thread.project ?? linked ?? GENERAL_PROJECT;
  const selected = projects.find((p) => p.name === project);
  const general = project === GENERAL_PROJECT;
  const checkout = active
    ? active.checkout
    : project === source?.project
      ? source.checkout
      : undefined;
  const defaultAgent = useAgentOf(selected);
  const runsWith = active?.runsWith ?? thread.runsWith;
  const agent = runsWith.agent || defaultAgent;

  const kind = request ? thread.kind : 'ask';
  const has = { request: !!request, response: !!(response || error) };
  const attached = (part: 'request' | 'response') => has[part] && !thread.detached.includes(part);
  const ask: ApiAsk = {
    kind,
    ...(attached('request') ? { request } : {}),
    ...(attached('response') ? { response, error: response ? undefined : error } : {}),
  };
  const code = general ? {} : { project, checkout };
  const key = JSON.stringify({ ...code, ask });
  const [retried, retry] = useState({ key, count: 0 });
  const count = retried.key === key ? retried.count : 0;
  useEffect(() => {
    let current = true;
    const at = `${count} ${key}`;
    void call('api.investigate', JSON.parse(key)).then((result) => {
      if (current)
        setRead(result.ok ? { at, data: result.data } : { at, error: result.error.message });
    });
    return () => {
      current = false;
    };
  }, [call, key, count]);
  const preview = read?.at === `${count} ${key}` ? read : undefined;

  const question = thread.drafts[kind] ?? preview?.data?.suggestion ?? '';
  const row = active && sessions.find((each) => each.id === active.session);
  const working = row?.lastState.state === 'working' || row?.lastState.state === 'queued';
  const ready =
    !!question.trim() &&
    !!preview?.data &&
    !acting &&
    (active ? !working : !!agent) &&
    (general || !!selected?.exists);

  const send = () =>
    act(async () => {
      setRefused(undefined);
      const asked = await call('api.investigate', { ...code, ask: { ...ask, question } });
      if (!asked.ok || !asked.data.prompt) {
        setRefused(asked.ok ? 'The message is empty.' : asked.error.message);
        return undefined;
      }
      const { prompt, attachments, revision } = asked.data;
      const last = row?.managed ? row.lastReply : undefined;
      const turn = {
        id: crypto.randomUUID(),
        kind,
        question: question.trim(),
        prompt,
        attachments,
        revision: revision ?? undefined,
        after: last?.at,
      };
      const drafts = { ...thread.drafts, [kind]: '' };
      if (active) {
        const sent = await call('sessions.send', { id: active.session, prompt });
        if (!sent.ok) {
          setRefused(sent.error.message);
          return undefined;
        }
        change((now) => {
          const previous = active.turns.at(-1);
          const reply = previous && answerOf(previous, row);
          const { conversations } = previous
            ? changeTurn(now, active.session, previous.id, { reply })
            : now;
          return {
            drafts,
            conversations: conversations.map((each) =>
              each.session === active.session ? { ...each, turns: [...each.turns, turn] } : each,
            ),
          };
        });
        return warningOf(sent.data);
      }
      const opened = await call('sessions.open', {
        ...(general ? { general: true } : { project, checkout }),
        agent,
        model: runsWith.model || undefined,
        goal: prompt,
      });
      if (!opened.ok) {
        setRefused(opened.error.message);
        return undefined;
      }
      const session = opened.data.id;
      change((now) => ({
        drafts,
        active: session,
        conversations: [
          ...now.conversations,
          {
            session,
            project,
            checkout,
            runsWith: { ...runsWith, agent: agent ?? '' },
            turns: [turn],
          },
        ],
      }));
      return warningOf(opened.data);
    });

  return {
    kind,
    message: { ask: { ...ask, question }, code },
    has,
    attached,
    toggle: (part: 'request' | 'response') =>
      change(({ detached }) => ({
        detached: detached.includes(part)
          ? detached.filter((each) => each !== part)
          : [...detached, part],
      })),
    preview: preview?.data,
    previewError: preview?.error,
    retry: () => retry({ key, count: count + 1 }),
    question,
    write: (text: string) => change((now) => ({ drafts: { ...now.drafts, [kind]: text } })),
    active,
    working,
    acting,
    ready,
    refused,
    send,
    project: {
      projects,
      value: project,
      onChange: (name: string) => change(() => ({ project: name })),
    },
    general,
    agent: {
      defaultAgent,
      value: runsWith,
      onChange: (value: Thread['runsWith']) => change(() => ({ runsWith: value })),
    },
  };
}
