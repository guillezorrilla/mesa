import type { ComponentProps } from 'react';
import { ResizeHandle } from '@/components/layout/ResizeHandle';
import { Dialog, DialogContent } from '@/components/ui/dialog';
import { rowId, ticketRow } from '@/features/tickets/list/GroupedTickets';
import { useKeptWidth } from '@/lib/window/useKeptWidth';
import { TicketSheet } from './TicketSheet';

/** The width bounds, and what stays in view beside the panel, in pixels. */
const PANEL_WIDTH = { min: 400, max: 1600, initial: 640, step: 32 };
const LIST_MIN = 160;

/**
 * One ticket in a sheet over the dimmed window, half as wide as Tasks until its edge is dragged. It
 * stays mounted while it is not `open`, so that it animates out; what it holds is read only while
 * it shows.
 */
export function TaskPanel({
  open,
  room,
  ...sheet
}: ComponentProps<typeof TicketSheet> & {
  open: boolean;
  /** How wide Tasks is, 0 until measured. */
  room: number;
}) {
  const bounds = room ? { ...PANEL_WIDTH, initial: Math.round(room / 2) } : PANEL_WIDTH;
  const [width, setWidth] = useKeptWidth('mesa.tasks.panel.width', bounds);
  return (
    <Dialog open={open} onOpenChange={(next) => !next && sheet.onClose()}>
      <DialogContent
        data-testid="task-panel"
        aria-describedby={undefined}
        showCloseButton={false}
        className="inset-y-2 right-2 left-auto flex max-w-none translate-x-0 translate-y-0 flex-col gap-0 rounded-xl p-0 shadow-2xl data-[state=open]:zoom-in-100 data-[state=closed]:zoom-out-100 data-[state=open]:slide-in-from-right-8 data-[state=closed]:slide-out-to-right-8 sm:max-w-none"
        style={{ width, maxWidth: `calc(100% - ${LIST_MIN}px)` }}
        // Not its first control, the resize edge.
        onOpenAutoFocus={(event) => {
          event.preventDefault();
          (event.currentTarget as HTMLElement).focus();
        }}
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          ticketRow(rowId(sheet.ticket))?.focus();
        }}
      >
        <ResizeHandle
          label="Resize ticket"
          edge="left"
          width={width}
          bounds={bounds}
          keep={LIST_MIN}
          onWidth={setWidth}
        />
        <TicketSheet {...sheet} />
      </DialogContent>
    </Dialog>
  );
}
