import type { ProjectRow, TreeRow } from '@mesa/core';
import {
  type ApiAsk,
  type ApiAsked,
  type ApiAttachment,
  type ApiRequest,
  type ApiResponse,
  GENERAL_PROJECT,
  sendable,
  WAITING_STATES,
} from '@mesa/core/browser';
import { useEffect, useState } from 'react';
import { warningOf } from '@/components/status/Toast';
import { useAgentOf } from '@/features/models/useDefaultAgent';
import { useCall } from '@/lib/calls/useCommand';
import { useDebouncedValue } from '@/lib/time/useDebouncedValue';
import { knownContext, matchesPreview, withoutContext } from './context';
import { followUp } from './followUps';
import type { Thread, Turn, useThreads } from './threads';
import { useAnswer } from './useAnswer';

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

export type AskProps = ReturnType<typeof useThreads> & {
  /** The project and worktree the collection was drafted from. */
  source?: { project: string; checkout?: string; file?: string };
  projects: ProjectRow[];
  sessions: readonly TreeRow[];
  request?: ApiRequest;
  sent?: ApiAsk['sent'];
  response?: ApiResponse;
  error?: string;
};

/** A linked checkout can belong to an unfinished session even while its agent is idle. */
function checkoutHolder(sessions: readonly TreeRow[], project: string, checkout: string) {
  const holds = (path?: string) => path === checkout || path?.startsWith(`${checkout}/`);
  const holder = sessions.find(
    (row) =>
      row.managed &&
      !row.endedAt &&
      ((row.project === project && holds(row.worktree?.path ?? row.cwd)) ||
        row.additional?.some((extra) => extra.project === project && holds(extra.worktree.path))),
  );
  return holder?.managed ? holder : undefined;
}

/** The question being written: its exact sanitized context, and the session it goes to. */
export function useAsk(props: AskProps) {
  const { thread, change, source, sessions, request, response, error } = props;
  const call = useCall();
  const { act, acting } = props.submission;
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
  const holder = !active && checkout ? checkoutHolder(sessions, project, checkout) : undefined;
  const agent = holder
    ? holder.agent === 'terminal'
      ? undefined
      : holder.agent
    : runsWith.agent || defaultAgent;

  const mode = request ? thread.kind : 'ask';
  const { kind, prompt: suggestion } = followUp(mode, request ? thread.drafts[mode] : undefined);
  const draftText = thread.drafts[mode] ?? suggestion;
  const needsProject = general && (mode === 'code' || mode === 'regression');
  const has = { request: !!request, response: !!(response || error) };
  const attached = (part: 'request' | 'response') => has[part] && !thread.detached.includes(part);
  const row = active ? sessions.find((each) => each.id === active.session) : holder;
  useAnswer(active, row, change);
  const previous = active?.turns.at(-1);
  const earlierExchange = !!previous && previous.exchange !== props.exchange;
  const context =
    active &&
    !earlierExchange &&
    previous?.reply &&
    row?.managed &&
    row.lastReply?.at === previous.repliedAt &&
    row.alive &&
    row.agent === active?.runsWith.agent
      ? knownContext(active, row.agentSessionId, (kind) =>
          kind === 'project' ? !general : attached(kind),
        )
      : {};
  const known = context.known ?? [];
  const reused = (attachments: ApiAttachment[]) =>
    known.filter(({ kind }) => !attachments.some((each) => each.kind === kind));
  const ask: ApiAsk = {
    ...context,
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
    ...(attached('response')
      ? { response, error: response?.exchange?.incomplete || !response ? error : undefined }
      : {}),
  };
  const code = general ? {} : { project, checkout };
  const key = JSON.stringify({ ...code, ask });
  const draft = JSON.stringify(ask.request);
  const editing = useDebouncedValue(draft) !== draft && !!draft;
  const [retried, retry] = useState({ key, count: 0 });
  const count = retried.key === key ? retried.count : 0;
  useEffect(() => {
    if (editing) return;
    let current = true;
    const at = `${count} ${key}`;
    void call('api.investigate', JSON.parse(key)).then((result) => {
      if (current)
        setRead(result.ok ? { at, data: result.data } : { at, error: result.error.message });
    });
    return () => {
      current = false;
    };
  }, [call, key, count, editing]);
  const preview = read?.at === `${count} ${key}` ? read : undefined;

  const question = draftText ?? preview?.data?.suggestion ?? '';
  const working = row?.lastState.state === 'working' || row?.lastState.state === 'queued';
  const waits = !!row && WAITING_STATES.has(row.lastState.state);
  const unavailable =
    (active || holder) &&
    (!row ||
      !sendable(row) ||
      row.agent !== agent ||
      (runsWith.agent && runsWith.agent !== agent) ||
      (runsWith.model && runsWith.model !== row.model));
  const canEditRequest = !props.sent && attached('request');
  const ready =
    !needsProject &&
    (mode !== 'request' || canEditRequest) &&
    !!question.trim() &&
    !!preview?.data &&
    !acting &&
    !working &&
    !waits &&
    !unavailable &&
    !!agent &&
    (general || !!selected?.exists);

  const send = () =>
    act(async () => {
      setRefused(undefined);
      let after: string | undefined;
      const existing = active?.session ?? holder?.id;
      if (existing) {
        const before = await call('sessions.chat', { id: existing, count: 1 });
        if (!before.ok) {
          setRefused(before.error.message);
          return undefined;
        }
        if (before.data.unavailable) {
          setRefused(before.data.unavailable);
          return undefined;
        }
        after = [...before.data.messages].reverse().find((item) => item.from !== 'steps')?.id;
      }
      const asked = await call('api.investigate', { ...code, ask: { ...ask, question } });
      if (!asked.ok || !asked.data.prompt) {
        setRefused(asked.ok ? 'The message is empty.' : asked.error.message);
        return undefined;
      }
      const { prompt, attachments, revision } = asked.data;
      if (!matchesPreview(preview?.data, asked.data)) {
        retry({ key, count: count + 1 });
        setRefused('The local evidence changed. Review it before asking again.');
        return undefined;
      }
      const turn: Turn = {
        id: crypto.randomUUID(),
        exchange: props.exchange,
        after,
        kind,
        question: question.trim(),
        prompt,
        attachments,
        reused: reused(attachments),
        agentSessionId: row?.agentSessionId,
        revision: revision ?? undefined,
      };
      const drafts = { ...thread.drafts, [mode]: suggestion ? undefined : '' };
      if (existing) {
        const sent = await call('sessions.send', { id: existing, prompt });
        if (!sent.ok) {
          setRefused(sent.error.message);
          return undefined;
        }
        change(({ conversations }) => ({
          drafts,
          kind: suggestion ? 'ask' : mode,
          active: existing,
          conversations: conversations.some((each) => each.session === existing)
            ? conversations.map((each) =>
                each.session === existing ? { ...each, turns: [...each.turns, turn] } : each,
              )
            : [
                ...conversations,
                {
                  session: existing,
                  project,
                  checkout,
                  runsWith: { agent: agent ?? '', model: holder?.model ?? '' },
                  turns: [turn],
                },
              ],
        }));
        return warningOf(sent.data);
      }
      const opened = await call('sessions.open', {
        apiAsk: true,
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
        kind: suggestion ? 'ask' : mode,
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
    needsProject,
    canEditRequest,
    earlierExchange,
    mode,
    message: { ask: { ...ask, question }, code },
    has,
    attached,
    /** Removed here, yet the session this question goes to read it earlier. */
    remembered: (part: 'request' | 'response') =>
      !attached(part) && props.readBy(active?.session ?? holder?.id).includes(part),
    /** A new conversation in this checkout goes to the session that holds it. */
    held: !!checkout,
    startWithout: (part: ApiAttachment['kind']) =>
      change((now) => withoutContext(now, part, part === 'project' ? GENERAL_PROJECT : project)),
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
    write: (text: string) => change((now) => ({ drafts: { ...now.drafts, [mode]: text } })),
    active,
    holder,
    row,
    working,
    waits,
    acting,
    ready,
    refused:
      unavailable && row && !working && !waits
        ? 'The selected agent or model is unavailable here. Start a new conversation or choose another checkout.'
        : refused,
    send,
    move: (id: string, open: (id: string) => void) =>
      act(async () => {
        const moved = await call('sessions.extractAsk', { id });
        if (!moved.ok) return { text: moved.error.message, tone: 'alert' };
        open(id);
        return undefined;
      }),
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
