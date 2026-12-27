import type { TreeRow } from '@mesa/core';
import { Muted } from '@/components/text/Muted';
import type { SentPrompt } from '../../selected/prompt/useSessionPrompt';
import { YOU } from './ChatRow';
import { HeldMessages } from './HeldMessages';

/** Until the agent echoes a prompt, show it alongside any messages held for Bot Home. */
export function PendingMessages({
  sessionId,
  row,
  sent,
  sending,
}: {
  sessionId: string;
  row?: TreeRow;
  sent?: SentPrompt;
  sending?: SentPrompt;
}) {
  const codex = row?.managed && row.agent === 'codex';
  return (
    <>
      {row?.managed && row.home && <HeldMessages sessionId={sessionId} sent={sent} />}
      {sending &&
        (/^\/\S/.test(sending.prompt.trimStart()) ? (
          <li className="flex opacity-60">
            <div className="flex w-full items-center gap-2 rounded-lg border bg-card px-3 py-2">
              <code className="font-mono text-sm">{sending.prompt.trim()}</code>
              <Muted size="xs">Running</Muted>
            </div>
          </li>
        ) : (
          <li className="flex flex-col items-end gap-1 opacity-60">
            <div className={YOU}>{sending.prompt}</div>
            {/* Mid-turn Codex takes it at once; the others hold it. */}
            <Muted size="xs">
              {row?.lastState.state === 'working' && !codex ? 'Queued' : 'Sending'}
            </Muted>
          </li>
        ))}
    </>
  );
}
