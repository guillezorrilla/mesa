import { use } from 'react';
import { KeyboardScreen } from '@/components/KeyboardScreen';
import { Composer } from '../compose/Composer';
import type { Reply } from '../compose/useReply';
import { PromptDock } from '../prompt/PromptDock';
import { TerminalBar } from '../terminal/TerminalBar';
import { TerminalBody } from '../terminal/TerminalBody';
import { SessionBody } from './SessionBody';
import { needsYou } from './sessionState';
import { useReadWhileOpen } from './useReadWhileOpen';
import type { SessionDetail } from './useSessionDetail';

/**
 * A session as its kind shows it, once read: a plain terminal's live output over its key row and
 * command line, or an agent's conversation over its reply bar (`reply`, so its sends show in it),
 * whose place the prompt it waits on takes.
 */
export function SessionView({
  id,
  session,
  reply,
}: {
  id: string;
  session: SessionDetail;
  reply: Reply;
}) {
  const { detail, error, keptAt, row: fallback } = use(session.read);
  useReadWhileOpen(id, detail?.row.unread === true);
  if (detail?.row.terminal)
    return (
      <KeyboardScreen bar={<TerminalBar id={id} />}>
        <TerminalBody detail={detail} error={error} keptAt={keptAt} onChange={session.again} />
      </KeyboardScreen>
    );
  const row = detail?.row ?? fallback;
  // Re-read settings after a queued effort takes effect, without polling streamed tokens.
  const turn = detail?.settings
    ? [id, detail.row.state, detail.row.since, detail.replies[0]?.at].join('/')
    : detail?.terminalModel
      ? [id, detail.row.agent, detail.row.state === 'idle' ? detail.row.since : 'busy'].join('/')
      : undefined;
  const needsPhotoUpdate =
    !detail?.photos && (row?.agent === 'codex' || row?.agent === 'antigravity');
  return (
    <KeyboardScreen
      bar={
        <PromptDock
          id={id}
          title={row?.title ?? ''}
          waiting={row !== undefined && needsYou(row.state)}
          since={row?.since ?? ''}
        >
          <Composer
            idleSince={row?.state === 'idle' ? row.since : undefined}
            turn={turn}
            id={id}
            reply={reply}
            needsPhotoUpdate={needsPhotoUpdate}
          />
        </PromptDock>
      }
    >
      <SessionBody session={session} echoes={reply.send.shown} />
    </KeyboardScreen>
  );
}
