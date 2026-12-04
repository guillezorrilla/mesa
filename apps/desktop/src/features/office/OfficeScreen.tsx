import type { ProjectRow, TreeRow } from '@mesa/core';
import {
  doingNow,
  FINAL_STATES,
  reportedState,
  sessionDetail,
  sessionTitle,
  WAITING_STATES,
} from '@mesa/core/browser';
import { useMemo, useRef, useState } from 'react';
import { Muted } from '@/components/Muted';
import { PageHeader } from '@/components/PageHeader';
import { StateBadge } from '@/features/sessions/StateBadge';
import { useElementWidth } from '@/lib/useElementWidth';
import { OfficeCanvas } from './OfficeCanvas';
import { officeRooms } from './officeLayout';
import { officePose } from './officePose';
import './office.css';

/**
 * The building's width in tiles as last measured, kept between visits: a guess on each return
 * would lay the rooms out anew and move everyone.
 */
let keptCols = 40;

/**
 * The Office (CONTEXT.md, Office): the board's sessions as pixel characters, one room per
 * project. For fun: it shows what the board already knows and decides nothing. A desk opens its
 * session; pointing at one, or tabbing to it, reads its details in the strip below.
 */
export function OfficeScreen(props: {
  sessions: readonly TreeRow[];
  projects: readonly ProjectRow[] | undefined;
  onSession: (id: string) => void;
}) {
  const { sessions } = props;
  const rooms = useMemo(
    () => officeRooms(sessions, props.projects ?? []),
    [sessions, props.projects],
  );
  const [peeked, setPeeked] = useState<string>();
  // The building is as wide as the pane allows: two screen pixels to an art pixel, 16 to a tile.
  const holder = useRef<HTMLDivElement>(null);
  const width = useElementWidth(holder, 0);
  if (width) keptCols = Math.max(24, Math.floor(width / 32));
  const peek = sessions.find((row) => row.id === peeked);
  const doing = peek && (doingNow(peek) ?? (peek.managed ? peek.lastOutput : undefined));
  const tally = { working: 0, waiting: 0, resting: 0, ended: 0 };
  for (const room of rooms)
    for (const desk of room.desks) {
      const state = reportedState(desk.row);
      if (state === 'working') tally.working++;
      else if (WAITING_STATES.has(state)) tally.waiting++;
      else if (FINAL_STATES.has(state)) tally.ended++;
      else tally.resting++;
    }
  return (
    <div data-testid="office-screen" className="flex min-h-full flex-col">
      <PageHeader title="Office" description="Every session at its seat, one room per project.">
        {rooms.length > 0 && (
          <p data-testid="office-summary" className="text-muted-foreground text-sm">
            {[
              `${tally.working} working`,
              `${tally.waiting} need you`,
              `${tally.resting} resting`,
              ...(tally.ended ? [`${tally.ended} ended`] : []),
            ].join(' · ')}
          </p>
        )}
      </PageHeader>
      <div ref={holder} className="flex-1 overflow-x-auto">
        {rooms.length === 0 ? (
          <Muted>Nobody is in. Start a session and it takes a desk.</Muted>
        ) : (
          <OfficeCanvas
            rooms={rooms}
            maxCols={keptCols}
            onOpen={props.onSession}
            onPeek={setPeeked}
          />
        )}
      </div>
      <div
        data-testid="office-details"
        className="sticky bottom-0 mt-4 flex min-h-11 flex-wrap items-center gap-x-3 gap-y-1 rounded-md border bg-card px-3 py-2 text-sm"
      >
        {peek ? (
          <>
            <StateBadge state={reportedState(peek)} />
            <span className="font-medium">{sessionTitle(peek)}</span>
            <span className="text-muted-foreground">{officePose(peek).says}</span>
            <span className="font-mono text-muted-foreground text-xs">{sessionDetail(peek)}</span>
            {doing && (
              <span className="min-w-0 flex-1 truncate text-muted-foreground">{doing}</span>
            )}
          </>
        ) : (
          <span className="text-muted-foreground">
            Point at a desk to see what its agent is doing; click it to open the session.
          </span>
        )}
      </div>
    </div>
  );
}
