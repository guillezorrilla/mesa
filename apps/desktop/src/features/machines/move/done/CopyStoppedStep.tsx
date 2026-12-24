import type { ReactNode } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { MachinePage } from '../../dialog/MachinePage';
import { MoveBar } from '../MoveBar';

/** A copy that was cut off: go on with it, or undo it. */
export function CopyStoppedStep(props: {
  name: string;
  error: string | undefined;
  undoLink: ReactNode;
  onGoOn: () => void;
}) {
  const { name } = props;
  return (
    <MachinePage
      title={`The copy to ${name} stopped`}
      line="What arrived stays there, and is not sent twice. This Mac is not changed."
      foot={
        <div className="flex items-center justify-between gap-2">
          {props.undoLink}
          <Button onClick={props.onGoOn}>Go on</Button>
        </div>
      }
    >
      <MoveBar at={3} />
      <ErrorLine>{props.error}</ErrorLine>
      <Muted>Go on when {name} answers again.</Muted>
    </MachinePage>
  );
}
