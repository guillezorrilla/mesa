import type { ProjectRow, TreeRow } from '@mesa/core';
import {
  type ApiAsk,
  type ApiAsked,
  type ApiAttachment,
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

// Upload labels, multipart values and inactive body editors never belong to an investigation.
function investigationRequest(request?: ApiRequest): ApiRequest | undefined {
  if (!request) return;
  const draft = request.bodyDraft;
  const upload = draft?.mode === 'binary' || draft?.mode === 'form-data';
  return {
    ...request,
    description: '',
    params: undefined,
    body: upload ? '' : request.body,
    bodyDraft: upload ? { mode: draft.mode, format: draft.format } : undefined,
  };
}

export type AskProps = {
  thread: Thread;
  change: Change;
  /** The project and worktree the collection was drafted from. */
  source?: { project: string; checkout?: string; file?: string };
  projects: ProjectRow[];
  sessions: readonly TreeRow[];
  request?: ApiRequest;
  sent?: ApiAsk['sent'];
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
  const sourceCheckout = project === source?.project ? source.checkout : undefined;
  const location = thread.location ?? 'source';
  const checkout = active ? active.checkout : location === 'source' ? sourceCheckout : undefined;
  const defaultAgent = useAgentOf(selected);
  const runsWith = active?.runsWith ?? thread.runsWith;
  const agent = runsWith.agent || defaultAgent;

  const kind = request ? thread.kind : 'ask';
  const has = { request: !!request, response: !!(response || error) };
  const attached = (part: 'request' | 'response') => has[part] && !thread.detached.includes(part);
  const row = active && sessions.find((each) => each.id === active.session);
  const previous = active?.turns.at(-1);
  const reply = previous && answerOf(previous, row);
  const known =
    previous &&
    reply &&
    row?.managed &&
    row.alive &&
    row.agent === active?.runsWith.agent &&
    (!previous.agentSessionId || previous.agentSessionId === row.agentSessionId)
      ? [...previous.attachments, ...previous.reused].filter(({ kind }) =>
          kind === 'project' ? !general : attached(kind),
        )
      : [];
  const reused = (attachments: ApiAttachment[]) =>
    known.filter(({ kind }) => !attachments.some((each) => each.kind === kind));
  const ask: ApiAsk = {
    ...(known.length ? { known } : {}),
    contract:
      kind === 'tests' && project === source?.project && attached('request') && !props.sent
        ? source.file
        : undefined,
    kind,
    ...(attached('request')
      ? props.sent
        ? { sent: props.sent }
        : { request: investigationRequest(request) }
      : {}),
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
      if (
        kind === 'tests' &&
        JSON.stringify(attachments) !== JSON.stringify(preview?.data?.attachments)
      ) {
        retry({ key, count: count + 1 });
        setRefused('The local evidence changed. Review it before asking again.');
        return undefined;
      }
      const last = row?.managed ? row.lastReply : undefined;
      const turn = {
        id: crypto.randomUUID(),
        kind,
        question: question.trim(),
        prompt,
        attachments,
        reused: reused(attachments),
        agentSessionId: row?.agentSessionId,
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
            turns: [{ ...turn, agentSessionId: opened.data.agentSessionId }],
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
    reused: preview?.data ? reused(preview.data.attachments) : [],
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
    checkout: sourceCheckout && {
      value: location,
      onChange: (next: typeof location) => {
        setRefused(undefined);
        change(() => ({ location: next }));
      },
    },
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
