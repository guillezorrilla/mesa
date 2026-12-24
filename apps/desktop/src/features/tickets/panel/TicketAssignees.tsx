import { PersonAvatar } from '@/components/figures/PersonAvatar';
import type { useTicketDetail } from './useTicketDetail';

/** Who a ticket is assigned to, and Assign to me while that is not the person. */
export function TicketAssignees({ read }: { read: ReturnType<typeof useTicketDetail> }) {
  const { assignees, mine, acting, assign } = read;
  return (
    <>
      {assignees.length ? (
        assignees.map((name) => (
          <span key={name} className="inline-flex items-center gap-2">
            <PersonAvatar name={name} />
            {name}
          </span>
        ))
      ) : (
        <span className="inline-flex items-center gap-2 text-muted-foreground">
          <PersonAvatar />
          Unassigned
        </span>
      )}
      {!mine && (
        <button
          type="button"
          className="rounded-sm text-primary outline-none hover:underline focus-visible:ring-[3px] focus-visible:ring-ring/50 disabled:opacity-50"
          disabled={acting}
          onClick={assign}
        >
          Assign to me
        </button>
      )}
    </>
  );
}
