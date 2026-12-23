import type { Config } from '@mesa/core';
import { useEffect, useEffectEvent } from 'react';
import { Muted } from '@/components/text/Muted';
import { useOptional } from '@/lib/calls/useCommand';
import { SharedConversationView } from '../../share/SharedConversationView';

/**
 * The start of a chat that goes on from a share: the shared conversation on its own background,
 * then the line where the person's own begins.
 */
export function SharedPart(props: {
  sessionId: string;
  terminal?: Config['terminal'];
  onOpenDiff?: () => void;
  /** It was drawn, which moves what is under it. */
  onDrawn: () => void;
}) {
  const { data, error } = useOptional('share.show', { session: props.sessionId });
  const drawn = useEffectEvent(props.onDrawn);
  useEffect(() => {
    if (data) drawn();
  }, [data]);
  if (!data)
    return error ? (
      <li>
        <Muted className="text-center">The shared conversation did not open: {error.message}</Muted>
      </li>
    ) : null;
  return (
    <>
      <li
        aria-label="Shared conversation"
        className="-mx-3 rounded-xl border bg-sidebar px-3 py-4 sm:-mx-4 sm:px-4"
      >
        <SharedConversationView
          shared={data}
          terminal={props.terminal}
          onOpenDiff={props.onOpenDiff}
        />
      </li>
      <li className="flex items-center gap-3 text-muted-foreground text-xs before:h-px before:flex-1 before:bg-border after:h-px after:flex-1 after:bg-border">
        Shared by someone else. You continue from here.
      </li>
    </>
  );
}
