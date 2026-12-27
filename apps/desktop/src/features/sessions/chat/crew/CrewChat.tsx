import { createContext, type ReactNode, use } from 'react';
import { useRefreshOnStamp } from '@/lib/calls/useRefreshOnStamp';
import type { CrewActions } from '../../crew/CrewPanel';
import { useCrew } from '../../crew/useCrew';

/** A coordinator's crew as its chat's cards read it: the Crew panel's read, and its actions. */
export type CrewChatValue = ReturnType<typeof useCrew> & { actions: CrewActions };

const CrewChatContext = createContext<CrewChatValue | undefined>(undefined);

/** The crew the chat's worker cards, report cards and crew strip read; none outside a coordinator's chat. */
export const useCrewChat = () => use(CrewChatContext);

/**
 * Reads session `sessionId`'s crew once for its whole chat, again on a new `stamp` (a child's
 * state changed on the Board), so every card and chip shows its worker live.
 */
export function CrewChat(props: {
  sessionId: string;
  stamp: string;
  actions?: CrewActions;
  children: ReactNode;
}) {
  const crew = useCrew(props.sessionId, !!props.actions);
  useRefreshOnStamp(props.stamp, () => props.actions && crew.refresh());
  return (
    <CrewChatContext value={props.actions ? { ...crew, actions: props.actions } : undefined}>
      {props.children}
    </CrewChatContext>
  );
}
