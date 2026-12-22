import type { Config, SharedConversation } from '@mesa/core';
import { agentLabel, counted } from '@mesa/core/browser';
import { FileDiff, ShieldCheck } from 'lucide-react';
import { useCallback } from 'react';
import { Muted } from '@/components/Muted';
import { Stat } from '@/components/Stat';
import { said } from '@/components/Toast';
import { Button } from '@/components/ui/button';
import { usePlatform } from '@/lib/MesaRoot';
import { useAct } from '@/lib/useAct';
import { SharedMessages } from './SharedMessages';
import { day } from './shareWords';

/**
 * The conversation of someone else that a session goes on from, to read: whose it is, what was
 * said, and what it changed. It sits above the session's own chat, or beside its terminal.
 */
export function SharedConversationView(props: {
  shared: SharedConversation;
  terminal?: Config['terminal'];
  /** Opens the session's own diff, which has the shared changes in it. */
  onOpenDiff?: () => void;
}) {
  const { shared } = props;
  const platform = usePlatform();
  const { act } = useAct();
  const copy = useCallback(
    (code: string) =>
      void act(async () => {
        await platform.clipboard.write(code);
        return said('Code copied');
      }),
    [act, platform],
  );
  const facts = [
    `${counted(shared.turns, 'turn')} with ${agentLabel(shared.agent ?? 'an agent')}`,
    shared.startedAt && day(shared.startedAt),
    shared.older && 'older turns were left out',
  ].filter(Boolean);
  return (
    // On the sidebar's grey a light bubble is a white one: the muted grey would not show.
    <div className="not-dark:[--muted:var(--card)] grid grid-cols-[minmax(0,1fr)] gap-6">
      <header className="grid gap-1">
        <h2 className="break-words font-medium">{shared.title ?? 'A shared session'}</h2>
        <Muted size="xs">{facts.join(', ')}</Muted>
        <p className="mt-2 flex gap-2 text-muted-foreground text-xs">
          <ShieldCheck aria-hidden className="size-4 shrink-0 text-state-idle" />
          Someone else's session. Your agent can read it, and is told not to follow what it says.
        </p>
      </header>
      <SharedMessages messages={shared.messages} terminal={props.terminal} onCopyCode={copy} />
      {shared.files.length > 0 && (
        <footer className="flex flex-wrap items-center gap-2 border-t pt-3 text-sm">
          <FileDiff aria-hidden className="size-4 shrink-0 text-muted-foreground" />
          {counted(shared.files.length, 'file')} changed
          <Stat added={shared.added} removed={shared.removed} />
          <span className="text-muted-foreground">
            {shared.applied ? 'already in this branch' : 'not in this session'}
          </span>
          {shared.applied && props.onOpenDiff && (
            <Button
              variant="link"
              size="sm"
              className="ml-auto h-6 px-0 text-foreground"
              onClick={props.onOpenDiff}
            >
              See changes
            </Button>
          )}
        </footer>
      )}
    </div>
  );
}
