import type { TreeRow } from '@mesa/core';
import { reportedState, switchable, WAITING_STATES } from '@mesa/core/browser';
import { MessagesSquare } from 'lucide-react';
import { useState } from 'react';
import { WorkspaceCard } from '@/components/layout/WorkspaceCard';
import { Button } from '@/components/ui/button';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import { ownSession, useNewSessions } from '../../useNewSessions';

/** How many new sessions a person opens in Terminal before Chat is offered. */
const AFTER = 5;

/**
 * Offers Chat once to a person whose sessions keep opening in Terminal, over the fifth new one:
 * what Chat adds, with a switch for this session and for every new one. Sessions a bot,
 * an automation or another session started are not the person's choice, so they do not count.
 */
export function ChatTip(props: {
  row: TreeRow | undefined;
  /** It shows as Terminal now. */
  terminal: boolean;
  onChat: () => void;
}) {
  const { row, terminal } = props;
  const own = terminal && row && switchable(row) ? ownSession(row) : undefined;
  const due = useNewSessions('mesa.chatTip', AFTER, own);
  // Not over a prompt that waits for an answer.
  return own && due && !WAITING_STATES.has(reportedState(own)) ? (
    <Offer onChat={props.onChat} />
  ) : null;
}

function Offer({ onChat }: { onChat: () => void }) {
  const config = useCommand('config.get');
  const run = useRun();
  const [closed, setClosed] = useState(false);
  if (
    closed ||
    config.data?.onboarding?.chatTip !== 'pending' ||
    config.data.terminal?.sessionView !== 'terminal'
  )
    return null;
  const answer = async (always: boolean) => {
    setClosed(true);
    if (always && !(await run('config.set', { path: 'terminal.sessionView', value: 'structured' })))
      return;
    await run('config.set', { path: 'onboarding.chatTip', value: 'dismissed' });
    await config.refreshEverywhere();
  };
  return (
    <div className="p-2">
      <WorkspaceCard
        testId="chat-tip"
        label="Tip"
        icon={MessagesSquare}
        title="Try this session in Chat"
        line="Same agent, easier to follow: its steps fold away, edits show as cards, you answer its questions with a click, and the model and mode are under the box. Switch back any time."
        action={
          <>
            <Button
              size="sm"
              variant="ghost"
              onClick={() => {
                void answer(true);
                onChat();
              }}
            >
              Always use Chat
            </Button>
            <Button
              size="sm"
              variant="secondary"
              onClick={() => {
                void answer(false);
                onChat();
              }}
            >
              Try Chat
            </Button>
          </>
        }
        closeLabel="Close tip"
        onClose={() => void answer(false)}
      />
    </div>
  );
}
