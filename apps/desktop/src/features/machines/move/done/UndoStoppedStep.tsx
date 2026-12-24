import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { MachinePage } from '../../dialog/MachinePage';

/** An undo that was cut off: it is done again before anything else. */
export function UndoStoppedStep({ name, onUndo }: { name: string; onUndo: () => void }) {
  return (
    <MachinePage
      title={`Undoing the copy to ${name} stopped`}
      line="Part of the copy may still be there. This Mac still has everything."
      foot={
        <div className="flex justify-end">
          <Button onClick={onUndo}>Undo the copy</Button>
        </div>
      }
    >
      <Muted>Undo it again when {name} answers. After that you can copy again.</Muted>
    </MachinePage>
  );
}
