import { mappedProject } from '@mesa/core/browser';
import { useEffect, useState } from 'react';
import { useToast } from '@/components/status/Toast';
import { useCall } from '@/lib/calls/useCommand';
import type { AskAbout, CloudAsked, CloudFilters } from '@/lib/client/projects/logs';
import { useCloudLogsConfig } from '../useCloudLogsConfig';
import { useLogAgent } from '../useLogAgent';

/** How often the answer is read while it streams: faster than the Logs panel's poll, so it reads as typing. */
const STREAM_MS = 700;

/** What a question changes: its filters (a quick investigation's), or what it is about. */
type Over = CloudFilters & AskAbout;
/** A question about to be asked. */
type Asked = { question: string; over?: Over };

/**
 * Ask (CONTEXT.md, Ask (logs)) for one conversation: asks with `filters`, streams the answer as it
 * comes (`asking`, read by the Ask's own stream token), asks once which project's code to read
 * (`picking`, kept in logs.fixProjects) when a service asked about maps to none, or, with none
 * asked, when none of the services of the entries shown (`shown`) does, and owns the first prod
 * Ask's confirmation (`confirming` names the GCP projects until the person confirms or cancels).
 */
export function useLogAsk(
  filters: CloudFilters,
  conversation: string | undefined,
  onAsked: (asked: CloudAsked) => void,
  shown: readonly string[] = [],
) {
  const { agent, name } = useLogAgent();
  const call = useCall();
  const toast = useToast();
  const { fixProjects, rememberFix } = useCloudLogsConfig();
  const [asking, setAsking] = useState<{
    question: string;
    stream: string | undefined;
    text: string;
  }>();
  const [confirming, setConfirming] = useState<Asked & { projects: string[] }>();
  const [picking, setPicking] = useState<Asked & { refs: string[] }>();
  const stream = asking?.stream;
  useEffect(() => {
    if (!stream) return;
    // One read at a time: a slow read is not overlapped by the next tick.
    let reading = false;
    const timer = window.setInterval(async () => {
      if (reading) return;
      reading = true;
      const live = await call('logs.asking', { stream });
      reading = false;
      const text = live.ok ? live.data.text : '';
      if (text)
        setAsking((now) => (now?.stream === stream && now.text !== text ? { ...now, text } : now));
    }, STREAM_MS);
    return () => window.clearInterval(timer);
  }, [stream, call]);
  const send = async ({ question, over }: Asked, allowProd = false) => {
    const token = agent === 'claude' ? crypto.randomUUID() : undefined;
    setAsking({ question, stream: token, text: '' });
    const result = await call('logs.ask', {
      ...filters,
      ...over,
      question,
      agent,
      conversation,
      allowProd,
      ...(token ? { stream: token } : {}),
    });
    setAsking(undefined);
    if (result.ok) {
      onAsked(result.data);
      return true;
    }
    const details = result.error.details as { reason?: string; projects?: string[] } | undefined;
    if (result.error.code === 'needs_approval' && details?.reason === 'prod_ask')
      setConfirming({ projects: details.projects ?? [], question, over });
    else toast(result.error.message);
    return false;
  };
  const ask = async (question: string, over?: Over) => {
    if (!question.trim()) return false;
    if (agent !== 'claude') return send({ question, over });
    const asked = over?.services ?? filters.services ?? [];
    const unmapped = asked.length
      ? asked.filter((ref) => !mappedProject(fixProjects, ref))
      : shown.some((ref) => mappedProject(fixProjects, ref))
        ? []
        : [...new Set(shown)];
    if (unmapped.length) {
      setPicking({ question, over, refs: unmapped });
      return true;
    }
    return send({ question, over });
  };
  return {
    ask,
    name,
    busy: asking !== undefined,
    /** The question being answered and the answer so far. */
    asking,
    confirming: confirming?.projects,
    confirm: async () => {
      const asked = confirming;
      setConfirming(undefined);
      if (asked) await send(asked, true);
    },
    cancel: () => setConfirming(undefined),
    /** The services whose code project is being picked. */
    picking: picking?.refs,
    pick: async (project: string) => {
      const asked = picking;
      setPicking(undefined);
      if (!asked) return;
      await rememberFix(asked.refs, project);
      await send(asked);
    },
    cancelPick: () => setPicking(undefined),
  };
}
