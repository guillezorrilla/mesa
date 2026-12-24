import type { ListedTicket } from '@mesa/core';
import { useAct } from '@/lib/calls/useAct';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import type { TicketStatus } from '@/lib/client/sources/tickets';
import { assigneesOf } from '../list/Assignees';
import type { TicketSession } from './ticketFields';

/**
 * A listed ticket's panel read: the ticket whole once it arrives (`full`), and until then what the
 * list says of whose it is and its sessions; and Assign to me, a move to another status, a comment
 * and the Jira fields it shows, after which it reads again (`onChanged` for the list, given the
 * status it moved to).
 */
export function useTicketDetail(ticket: ListedTicket, onChanged: (to?: TicketStatus) => void) {
  const detail = useCommand('tickets.show', { id: ticket.id, site: ticket.site });
  const run = useRun();
  const { acting, act } = useAct();
  const full = detail.data;
  const mine = full?.mine ?? ticket.mine;
  const read =
    full && ('assignees' in full ? full.assignees : full.assignee ? [full.assignee] : []);
  const assignees = read?.map((a) => a.name) ?? assigneesOf(ticket);
  // The panel's read does not say a session's state; the list may.
  const sessions: TicketSession[] = (full?.sessions ?? ticket.sessions).map((session) => ({
    ...session,
    state: ticket.sessions.find((each) => each.id === session.id)?.state ?? null,
  }));
  return {
    full,
    failed: detail.error && !full ? detail.error.message : undefined,
    mine,
    assignees,
    sessions,
    refresh: detail.refresh,
    acting,
    assign: () =>
      void act(async () => {
        if (await run('tickets.assign', { id: ticket.id, site: ticket.site })) {
          await detail.refresh();
          onChanged();
        }
        return undefined;
      }),
    move: (to: TicketStatus) =>
      void act(async () => {
        const moved = await run('tickets.move', {
          id: ticket.id,
          site: ticket.site,
          status: to.name,
        });
        if (moved) {
          await detail.refresh();
          onChanged(to);
        }
        return undefined;
      }),
    /** Adds a comment; whether the tracker took it. */
    comment: async (text: string) => {
      let added = false;
      await act(async () => {
        added = !!(await run('tickets.comment', { id: ticket.id, site: ticket.site, text }));
        // Also after a failure: an answer lost on the way back may still have added it.
        await detail.refresh();
        return undefined;
      });
      return added;
    },
    setFields: (ids: string[]) =>
      void act(async () => {
        if (await run('tickets.fieldsSet', { ids })) await detail.refresh();
        return undefined;
      }),
  };
}
