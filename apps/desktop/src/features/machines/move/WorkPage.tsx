import type { MachineMove } from '@mesa/core';
import { useState } from 'react';
import { Working } from '@/components/status/Working';
import type { MachineMoveChoice } from '@/lib/client/mesa/machineMoves';
import { usePlace } from '@/lib/place/usePlace';
import { CodePage } from '../code/CodePage';
import type { PageProps } from '../dialog/MachineDialog';
import { MachinePage } from '../dialog/MachinePage';
import { LookAgain } from '../setup/LookAgain';
import { useSetup } from '../setup/useSetup';
import { agentsOf } from '../signIn/agents';
import { CopyPage } from './CopyPage';
import { CopyStoppedPage } from './CopyStoppedPage';
import { MovedPage } from './MovedPage';
import { ReadyPage } from './ReadyPage';
import { useChoice } from './useChoice';
import { useCopy } from './useCopy';
import { useMachineMove } from './useMachineMove';
import { useMoveEnds } from './useMoveEnds';

const chosen = ({ projects, without, take }: MachineMove): MachineMoveChoice => ({
  projects,
  without,
  take,
});

/** What goes to a connected machine, found where it was left: to bring, on its way, stopped, or there. */
export function WorkPage(
  props: PageProps & {
    name: string;
    /** Shows the machine; none while the window shows it already. */
    onOpen: (() => void) | undefined;
    onClose: () => void;
  },
) {
  const { name, onView, onClose } = props;
  const { known } = usePlace();
  const setup = useSetup(name);
  const choice = useChoice();
  const { move, loaded, unread, busy, error, look, copy } = useMachineMove(name);
  /** The person copies again, over what is there. */
  const [more, setMore] = useState(false);
  const files = useCopy({ name, copy, onCopied: () => over() });
  const leave = props.onOpen ?? onClose;
  const next = () => {
    // Without an agent nothing goes on there: the page that signs in to one comes first.
    if (agentsOf(setup.setup?.steps).some(({ state }) => state === 'done')) leave();
  };
  const ends = useMoveEnds({ name, onChanged: look, onUsed: next });
  const [seen, setSeen] = useState(false);
  /** The sign-ins to where the code is come before the person goes over: bots there need them. */
  const [coded, setCoded] = useState(false);
  const over = () => {
    files.leave();
    setMore(false);
    // What came now may need another host.
    setCoded(false);
  };
  if (!loaded)
    return (
      <MachinePage title={name} line="Looking at what was copied before.">
        <LookAgain error={unread} looking={false} onLook={() => void look()} />
        {!unread && <Working>One moment.</Working>}
      </MachinePage>
    );
  if (busy || files.state)
    return (
      <CopyPage
        name={name}
        choice={files.choice ?? (move && chosen(move))}
        state={files.state}
        move={move}
        error={error}
        onDecide={files.decide}
        onAgain={files.again}
        onBack={files.leave}
        onClose={onClose}
      />
    );
  if (move && (move.undoing || (move.state === 'copying' && !more)))
    return (
      <CopyStoppedPage
        name={name}
        undoing={!!move.undoing}
        onGoOn={() => files.start(chosen(move))}
        onUndo={() => onView({ view: 'undo', name })}
      />
    );
  const failed = ends.used && !seen ? ends.used : undefined;
  if (move?.state === 'copied' && !more && !move.used && move.projects.length > 0 && !coded)
    return <CodePage name={name} next="Go on" onNext={() => setCoded(true)} />;
  if (move?.state === 'copied' && !more && (!move.used || failed))
    return (
      <MovedPage
        name={name}
        acting={ends.acting}
        error={ends.error}
        used={failed}
        onUse={ends.goOver}
        onLater={onClose}
        onMore={() => setMore(true)}
        onNext={() => {
          setSeen(true);
          next();
        }}
      />
    );
  return (
    <ReadyPage
      name={name}
      state={setup}
      choice={choice}
      moved={!!move?.used && !more}
      onMore={() => setMore(true)}
      onCopy={() => files.start(choice.choice)}
      onConnect={() => {
        const machine = known?.machines.find((each) => each.name === name);
        onView({ view: 'connect', to: machine?.address ?? machine?.alias ?? name });
      }}
      onOpen={props.onOpen}
      onClose={onClose}
    />
  );
}
