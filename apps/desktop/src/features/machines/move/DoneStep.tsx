import type { MachineMove, MachineMoveEnd, MachineMoveUse, MachineSetup } from '@mesa/core';
import { CircleCheck } from 'lucide-react';
import { useState } from 'react';
import { ChoiceCards } from '@/components/controls/ChoiceCards';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { MoveList } from '@/features/profile/move/MoveList';
import { listed } from '@/features/profile/move/moveWords';
import { useAct } from '@/lib/calls/useAct';
import { usePlace } from '@/lib/place/usePlace';
import { MachinePage } from '../dialog/MachinePage';
import { NO_ANSWER } from '../machineWords';
import { isSignIn } from '../setup/groups';
import { MoveBar } from './MoveBar';
import { MoveGroup } from './MoveGroup';
import { MoveRow } from './MoveRow';

type Props = {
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
};

/** After the copy: go over to the machine or not yet, what is left to do there, and the way back. */
export function DoneStep(props: Props) {
  const { name, move, onChanged, onOpen, onClose } = props;
  const { mac, changed } = usePlace();
  const { acting, act } = useAct();
  const [error, setError] = useState<string>();
  const [use, setUse] = useState<'machine' | 'later'>('machine');
  const [used, setUsed] = useState<MachineMoveUse>();
  const [undoing, setUndoing] = useState(false);
  const [undone, setUndone] = useState<MachineMoveEnd>();
  const whole = move.state === 'copied';

  const goOver = () =>
    void act(async () => {
      setError(undefined);
      const answer = await mac?.call('machines.moves.use', { name }).catch(() => undefined);
      if (!answer?.ok) setError(answer?.error.message ?? NO_ANSWER);
      else if (answer.data.failed.length || !onOpen) {
        setUsed(answer.data);
        await onChanged();
      } else onOpen();
      changed(name);
      return undefined;
    });
  const undo = () =>
    void act(async () => {
      setError(undefined);
      const answer = await mac?.call('machines.moves.undo', { name }).catch(() => undefined);
      changed(name);
      if (answer?.ok) setUndone(answer.data);
      else {
        setError(answer?.error.message ?? NO_ANSWER);
        await onChanged();
      }
      return undefined;
    });

  if (undone) return <Undone {...props} end={undone} />;
  if (undoing)
    return (
      <MachinePage
        title="Undo the copy?"
        line="This Mac still has everything."
        foot={
          <div className="flex justify-end gap-2">
            <Button variant="outline" disabled={acting} onClick={() => setUndoing(false)}>
              Cancel
            </Button>
            <Button variant="destructive" disabled={acting} onClick={undo}>
              {acting ? 'Removing' : 'Remove the copy'}
            </Button>
          </div>
        }
      >
        <Muted>
          This removes from {name} what was copied. What you changed on {name} since then stays
          there.
          {move.used && ' Bots and automations stay paused on this Mac until you turn them on.'}
        </Muted>
        <ErrorLine>{error}</ErrorLine>
      </MachinePage>
    );
  const undoLink = (
    <Button variant="link" className="px-0" disabled={acting} onClick={() => setUndoing(true)}>
      Undo the copy
    </Button>
  );
  if (move.undoing)
    return (
      <MachinePage
        title={`Undoing the copy to ${name} stopped`}
        line="Part of the copy may still be there. This Mac still has everything."
        foot={
          <div className="flex justify-end">
            <Button onClick={() => setUndoing(true)}>Undo the copy</Button>
          </div>
        }
      >
        <Muted>Undo it again when {name} answers. After that you can copy again.</Muted>
      </MachinePage>
    );
  if (!whole)
    return (
      <MachinePage
        title={`The copy to ${name} stopped`}
        line="What arrived stays there, and is not sent twice. This Mac is not changed."
        foot={
          <div className="flex items-center justify-between gap-2">
            {undoLink}
            <Button onClick={props.onGoOn}>Go on</Button>
          </div>
        }
      >
        <MoveBar at={3} />
        <ErrorLine>{props.error}</ErrorLine>
        <Muted>Go on when {name} answers again.</Muted>
      </MachinePage>
    );
  const agents = props.setup?.steps.filter(isSignIn) ?? [];
  const missing = agents.filter(({ state }) => state !== 'done').map(({ title }) => title);
  const connect = move.connect.filter((each) => !missing.includes(each));
  return (
    <MachinePage
      title={`${name} has it all`}
      line="Every copy was read again and matches. Nothing was removed from this Mac."
      foot={
        <div className="flex items-center justify-between gap-2">
          {undoLink}
          <div className="flex gap-2">
            <Button variant="outline" disabled={acting} onClick={props.onSetup}>
              Finish setup
            </Button>
            {move.used ? (
              <Button onClick={onOpen ?? onClose}>{onOpen ? `Open ${name}` : 'Close'}</Button>
            ) : use === 'machine' ? (
              <Button disabled={acting} onClick={goOver}>
                {acting ? 'Pausing here first' : `Use ${name}`}
              </Button>
            ) : (
              <Button onClick={onClose}>Done</Button>
            )}
          </div>
        </div>
      }
    >
      <MoveBar at={4} />
      <ErrorLine>{props.error}</ErrorLine>
      <div className="flex items-center justify-between gap-2">
        <p className="flex items-center gap-2 text-sm">
          <CircleCheck aria-hidden className="size-5 text-state-idle" /> Copied and checked
        </p>
        <Button size="sm" variant="outline" disabled={acting} onClick={props.onMore}>
          Copy more
        </Button>
      </div>
      {move.used ? (
        <Muted>
          You use {name} now. Bots and automations run there and are paused on this Mac.
        </Muted>
      ) : (
        <ChoiceCards
          label="Which one do you use"
          value={use}
          onChange={setUse}
          choices={[
            [
              'machine',
              `Use ${name} from now on`,
              'Mesa opens there. Bots and automations run there and pause on this Mac, so nothing runs twice. New notes go to the vault there.',
            ],
            [
              'later',
              'Not yet, I want to look first',
              `This Mac goes on as before. Bots and automations stay off on ${name}.`,
            ],
          ]}
        />
      )}
      <ErrorLine>{error}</ErrorLine>
      {used && used.failed.length > 0 && (
        <MoveGroup title={`Not on yet on ${name}`}>
          {used.failed.map((each) => (
            <MoveRow key={each.name} title={each.name} line={each.why} />
          ))}
        </MoveGroup>
      )}
      <MoveGroup title={`Left to do on ${name}`}>
        {missing.length > 0 && (
          <MoveRow
            title={`Sign in to ${listed(missing)}`}
            line="Their sessions are there, and go on once you sign in. Setup has the steps."
          />
        )}
        {connect.length > 0 && (
          <MoveRow
            title={`Connect ${listed(connect)}`}
            line="Keys and sign-ins are never copied, also not those in a repository's address."
          />
        )}
        <MoveRow
          title="Sign in to GitHub"
          line="So that sessions there can push and open pull requests."
        />
        <MoveRow
          title="Install what your projects need"
          line="Such as Node or Rust. Folders like node_modules are not copied, they are made again there."
        />
      </MoveGroup>
    </MachinePage>
  );
}

function Undone({ name, end, onClose }: Props & { end: MachineMoveEnd }) {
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
