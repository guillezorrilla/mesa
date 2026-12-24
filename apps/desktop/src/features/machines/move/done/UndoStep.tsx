import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { MachinePage } from '../../dialog/MachinePage';

/** Asks before the copy is taken off the machine. */
export function UndoStep(props: {
  name: string;
  /** Whether the machine is the one in use. */
  used: boolean;
  acting: boolean;
  error: string | undefined;
  onCancel: () => void;
  onUndo: () => void;
}) {
  const { name, acting } = props;
  return (
    <MachinePage
      title="Undo the copy?"
      line="This Mac still has everything."
      foot={
        <div className="flex justify-end gap-2">
          <Button variant="outline" disabled={acting} onClick={props.onCancel}>
            Cancel
          </Button>
          <Button variant="destructive" disabled={acting} onClick={props.onUndo}>
            {acting ? 'Removing' : 'Remove the copy'}
          </Button>
        </div>
      }
    >
      <Muted>
        This removes from {name} what was copied. What you changed on {name} since then stays there.
        {props.used && ' Bots and automations stay paused on this Mac until you turn them on.'}
      </Muted>
      <ErrorLine>{props.error}</ErrorLine>
    </MachinePage>
  );
}
