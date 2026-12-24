import type { MachineMoveEnd } from '@mesa/core';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { MoveList } from '@/features/profile/move/MoveList';
import { listed } from '@/features/profile/move/moveWords';
import { MachinePage } from '../../dialog/MachinePage';

/** After the undo: what stays on the machine, and what is still paused here. */
export function UndoneStep(props: { name: string; end: MachineMoveEnd; onClose: () => void }) {
  const { name, end, onClose } = props;
  const paused = [...end.paused.bots, ...end.paused.automations];
  return (
    <MachinePage
      title={end.stays.length ? 'Not everything was removed' : 'Copy undone'}
      line="This Mac still has everything."
      foot={
        <div className="flex justify-end">
          <Button onClick={onClose}>Close</Button>
        </div>
      }
    >
      {end.stays.length > 0 && <MoveList name={`Stays on ${name}`} open items={end.stays} />}
      {paused.length > 0 && <Muted>Still paused on this Mac: {listed(paused)}.</Muted>}
      {!end.stays.length && !paused.length && <Muted>You can copy again later.</Muted>}
    </MachinePage>
  );
}
