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
import { CopyPage } from './copy/CopyPage';
import { CopyStoppedPage } from './copy/CopyStoppedPage';
import { useCopy } from './copy/useCopy';
import { MovedPage } from './MovedPage';
import { ReadyPage } from './ReadyPage';
import { useChoice } from './useChoice';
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
    /** Its code was connected just now. */
    coded?: boolean | undefined;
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
  const files = useCopy({ name, copy });
  /** A copy ran while the window was open: its end is shown, and the person goes on from there. */
  const [watched, setWatched] = useState(false);
  if (busy && !watched) setWatched(true);
  const leave = props.onOpen ?? onClose;
  const next = () => {
    const steps = setup.setup?.steps;
    // Without an agent nothing goes on there, and one that may not run in the folders waits in each: the page that asks comes first.
    if (
      agentsOf(steps).some(({ state }) => state === 'done') &&
      !steps?.some(({ id, state }) => id === 'trust' && state === 'todo')
    )
      leave();
  };
  const ends = useMoveEnds({ name, onChanged: look, onUsed: next });
  const [seen, setSeen] = useState(false);
  /** The sign-ins to where the code is come before the person goes over: bots there need them. */
  const [coded, setCoded] = useState(props.coded ?? false);
  const leaveCopy = () => {
    files.leave();
    setWatched(false);
  };
  const over = () => {
    leaveCopy();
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
  const arrived =
    watched &&
    !busy &&
    !error &&
    move?.state === 'copied' &&
    (!files.state || files.state.at === 'copy');
  if (busy || files.state || arrived)
    return (
      <CopyPage
        name={name}
        choice={files.choice ?? (move && chosen(move))}
        state={files.state}
        move={move}
        arrived={arrived}
        error={error}
        onDecide={files.decide}
        onAgain={files.again}
        onBack={leaveCopy}
        onNext={over}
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
    return <CodePage name={name} next="Continue" skips onNext={() => setCoded(true)} />;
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
