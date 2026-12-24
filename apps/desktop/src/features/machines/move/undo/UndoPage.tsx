import { Working } from '@/components/status/Working';
import { MachinePage } from '../../dialog/MachinePage';
import { LookAgain } from '../../setup/LookAgain';
import { useMachineMove } from '../useMachineMove';
import { useMoveEnds } from '../useMoveEnds';
import { UndoneStep } from './UndoneStep';
import { UndoStep } from './UndoStep';

/** Takes what was copied to a machine off it again. */
export function UndoPage({ name, onClose }: { name: string; onClose: () => void }) {
  const { move, loaded, unread, look } = useMachineMove(name);
  const { acting, error, undone, undo } = useMoveEnds({ name, onChanged: look });
  if (undone) return <UndoneStep name={name} end={undone} onClose={onClose} />;
  if (!loaded)
    return (
      <MachinePage title="Undo the copy?" line="Looking at what was copied.">
        <LookAgain error={unread} looking={false} onLook={() => void look()} />
        {!unread && <Working>One moment.</Working>}
      </MachinePage>
    );
  return (
    <UndoStep
      name={name}
      used={!!move?.used}
      acting={acting}
      error={error}
      onCancel={onClose}
      onUndo={undo}
    />
  );
}
