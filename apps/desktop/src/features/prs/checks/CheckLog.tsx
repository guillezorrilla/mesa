import { Check, Send } from 'lucide-react';
import { useState } from 'react';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { ErrorLine } from '@/components/status/ErrorLine';
import { AnsiLines } from '@/components/text/AnsiLines';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { type CommandError, useOptional } from '@/lib/calls/useCommand';
import type { SendToAgent } from './useSendToAgent';

/** How much of a log shows at first: its end, where a failure is. */
const TAIL = 40;

/** The check's page, when `error` is that its log is no longer kept. */
function goneAt({ details }: CommandError) {
  const { reason, url } = (details ?? {}) as { reason?: string; url?: string };
  return reason === 'log-gone' ? url : undefined;
}

/** What one check printed, read as it opens; a failing one can go to the session's agent, if any. */
export function CheckLog(props: {
  project: string;
  log: string;
  failing: boolean;
  /** With none, there is no one to fix it. */
  agent?: SendToAgent;
}) {
  const { log, agent } = props;
  const { data, error } = useOptional('prs.log', { project: props.project, log });
  const [all, setAll] = useState(false);
  const page = error && goneAt(error);
  const lines = all ? data?.lines : data?.lines.slice(-TAIL);
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] justify-items-start gap-2 px-3 pt-1 pb-3">
      {page ? (
        <Muted size="xs">
          This log is no longer kept. <ExternalLink href={page}>Open its page</ExternalLink>
        </Muted>
      ) : (
        error && <ErrorLine className="break-words text-xs">{error.message}</ErrorLine>
      )}
      {!data && !error && <Muted size="xs">Reading the log...</Muted>}
      {data && lines && (
        <>
          {data.lines.length > lines.length && (
            <Button size="xs" variant="ghost" onClick={() => setAll(true)}>
              Show all {data.lines.length} lines
            </Button>
          )}
          {all && data.total > data.lines.length && (
            <Muted size="xs">
              The last {data.lines.length} of {data.total} lines.
            </Muted>
          )}
          {lines.length ? (
            <AnsiLines wrap lines={lines} className="max-h-96 w-full overflow-auto border" />
          ) : (
            <Muted size="xs">It printed nothing.</Muted>
          )}
        </>
      )}
      {props.failing &&
        !page &&
        agent &&
        (agent.sent({ log }) ? (
          <Muted size="xs" className="flex items-center gap-1.5">
            <Check aria-hidden className="size-3.5" /> The agent has it
          </Muted>
        ) : (
          <Button
            size="sm"
            variant="outline"
            disabled={agent.acting}
            onClick={() => void agent.send({ log })}
          >
            <Send aria-hidden /> Ask the agent to fix it
          </Button>
        ))}
    </div>
  );
}
