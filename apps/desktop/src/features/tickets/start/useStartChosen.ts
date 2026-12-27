import type { Agent, TicketDefaults } from '@mesa/core';
import { ticketBranch } from '@mesa/core/browser';
import { useToast, warningOf } from '@/components/status/Toast';
import { useRun } from '@/lib/calls/useCommand';
import type { StartTicket } from './startTicket';

/** What the start chooser starts. */
type Chosen = {
  project: string;
  /** Unset is the project's default. */
  agent: Agent | undefined;
  model: string | undefined;
  worktree: boolean;
  /** From a ticket: whether it goes to the session and moves, and its project's saved defaults. */
  ticket?: { of: StartTicket; include: boolean; move: boolean; defaults: TicketDefaults };
};

/**
 * Starts what was chosen and resolves its session's id, or nothing when a step failed, its error
 * already toasted. From a ticket it is assigned and moved first, then imported and given its Ticket
 * start's prompt; once started, the project is kept as the last one of the ticket's scope.
 */
export function useStartChosen() {
  const run = useRun();
  const toast = useToast();
  return async ({ project, agent, model, worktree, ticket }: Chosen) => {
    let from: { from?: string; goal?: string; branch?: string } = {};
    if (ticket) {
      const { of, defaults } = ticket;
      const one = { id: of.id, site: of.site };
      if (defaults.assign && !of.mine && !(await run('tickets.assign', one))) return undefined;
      // A failed move is toasted and the start goes on: the session matters more than the board.
      if (ticket.move) await run('tickets.progress', one);
      if (ticket.include) {
        const links = [of.url];
        const imported = await run('imports.add', { project, links, notes: defaults.notes });
        if (!imported) return undefined;
        // With no prompt named it takes the project's ticket prompt.
        const built = await run('imports.goal', {
          project,
          from: imported.items[0]?.snapshot ?? of.key,
          kind: defaults.kind,
        });
        if (!built) return undefined;
        from = { from: built.selector ?? built.id, goal: built.goal };
      } else if (worktree) from = { branch: ticketBranch(of.key, of.summary) };
    }
    const opened = await run('sessions.open', {
      project,
      ...(agent ? { agent } : {}),
      ...(model ? { model } : {}),
      ...from,
      // Mesa names the branch, after the ticket when there is one.
      ...(worktree && !from.branch ? { worktree } : {}),
    });
    if (!opened) return undefined;
    const warning = warningOf(opened);
    if (warning) toast(warning.text, warning.tone);
    if (ticket) await run('tickets.lastProject', { scope: ticket.of.scope, project });
    return opened.id;
  };
}
