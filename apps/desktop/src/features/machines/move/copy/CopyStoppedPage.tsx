import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { MachinePage } from '../../dialog/MachinePage';

/** A copy, or the undo of one, that was cut off before: go on with it. */
export function CopyStoppedPage(props: {
  name: string;
  undoing: boolean;
  onGoOn: () => void;
  onUndo: () => void;
}) {
  const { name, undoing, onUndo } = props;
  return (
    <MachinePage
      title={undoing ? `Undoing the copy to ${name} stopped` : `The copy to ${name} stopped`}
      line={
        undoing
          ? 'Part of the copy may still be there. This Mac still has everything.'
          : 'What arrived stays there, and is not sent twice. This Mac is not changed.'
      }
      aside={
        !undoing && (
          <Button variant="outline" onClick={onUndo}>
            Undo the copy
          </Button>
        )
      }
      out="Close"
      foot={
        undoing ? (
          <Button onClick={onUndo}>Undo the copy</Button>
        ) : (
          <Button onClick={props.onGoOn}>Go on</Button>
        )
      }
    >
      <Muted>
        {undoing
          ? `Undo it again when ${name} answers. After that you can copy again.`
          : `Go on when ${name} answers again.`}
      </Muted>
    </MachinePage>
  );
}
