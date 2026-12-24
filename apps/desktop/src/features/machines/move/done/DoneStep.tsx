import type { MachineMove, MachineSetup } from '@mesa/core';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { CopiedStep } from './CopiedStep';
import { CopyStoppedStep } from './CopyStoppedStep';
import { UndoneStep } from './UndoneStep';
import { UndoStep } from './UndoStep';
import { UndoStoppedStep } from './UndoStoppedStep';
import { useMoveEnds } from './useMoveEnds';

/** After the copy: go over to the machine or not yet, what is left to do there, and the way back. */
export function DoneStep(props: {
  name: string;
  move: MachineMove;
  error: string | undefined;
  setup: MachineSetup | undefined;
  /** Copies again what a lost connection left. */
  onGoOn: () => void;
  /** Chooses again, for what ended or came since. */
  onMore: () => void;
  onChanged: () => Promise<void>;
  onOpen: (() => void) | undefined;
  onSetup: () => void;
  onClose: () => void;
}) {
  const { name, move, onOpen, onClose } = props;
  // Kept here, over every screen: a cancelled undo comes back to the same choice, list and error.
  const ends = useMoveEnds(props);
  const { acting, error, undone, undo } = ends;
  const [undoing, setUndoing] = useState(false);

  if (undone) return <UndoneStep name={name} end={undone} onClose={onClose} />;
  // The screens below are called, not rendered: React then keeps one page, with its focus and scroll.
  if (undoing)
    return UndoStep({
      name,
      used: move.used,
      acting,
      error,
      onCancel: () => setUndoing(false),
      onUndo: undo,
    });
  if (move.undoing) return UndoStoppedStep({ name, onUndo: () => setUndoing(true) });
  const undoLink = (
    <Button variant="link" className="px-0" disabled={acting} onClick={() => setUndoing(true)}>
      Undo the copy
    </Button>
  );
  if (move.state !== 'copied')
    return CopyStoppedStep({ name, error: props.error, undoLink, onGoOn: props.onGoOn });
  return CopiedStep({
    name,
    move,
    setup: props.setup,
    copyError: props.error,
    ends,
    undoLink,
    onMore: props.onMore,
    onOpen,
    onSetup: props.onSetup,
    onClose,
  });
}
