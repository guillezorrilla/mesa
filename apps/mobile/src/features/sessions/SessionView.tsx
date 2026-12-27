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
  const { detail, error, keptAt } = use(session.read);
  useReadWhileOpen(id, detail?.row.unread === true);
  if (detail?.row.terminal)
    return (
      <KeyboardScreen bar={<TerminalBar id={id} />}>
        <TerminalBody detail={detail} error={error} keptAt={keptAt} onChange={session.again} />
      </KeyboardScreen>
    );
  const row = detail?.row;
  return (
    <KeyboardScreen
      bar={
        <PromptDock
          id={id}
          title={row?.title ?? ''}
          waiting={row !== undefined && needsYou(row.state)}
          since={row?.since ?? ''}
        >
          <Composer id={id} reply={reply} />
        </PromptDock>
      }
    >
      <SessionBody session={session} echoes={reply.send.shown} />
    </KeyboardScreen>
  );
}
