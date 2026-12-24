import type { MachineMove, MachineSetup } from '@mesa/core';
import { CircleCheck } from 'lucide-react';
import type { ReactNode } from 'react';
import { ChoiceCards } from '@/components/controls/ChoiceCards';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { listed } from '@/features/profile/move/moveWords';
import { MachinePage } from '../../dialog/MachinePage';
import { stepsOf } from '../../setup/groups';
import { MoveBar } from '../MoveBar';
import { MoveGroup } from '../MoveGroup';
import { MoveRow } from '../MoveRow';
import type { useMoveEnds } from './useMoveEnds';

/** Everything arrived: go over to the machine or not yet, and what is left to do there. */
export function CopiedStep(props: {
  name: string;
  move: MachineMove;
  setup: MachineSetup | undefined;
  /** What stopped a later copy. */
  copyError: string | undefined;
  ends: ReturnType<typeof useMoveEnds>;
  undoLink: ReactNode;
  onMore: () => void;
  onOpen: (() => void) | undefined;
  onSetup: () => void;
  onClose: () => void;
}) {
  const { name, move, onOpen, onClose } = props;
  const { acting, error, use, setUse, used, goOver } = props.ends;
  const agents = stepsOf('agents', props.setup?.steps);
  const missing = agents.filter(({ state }) => state !== 'done').map(({ title }) => title);
  const connect = move.connect.filter((each) => !missing.includes(each));
  return (
    <MachinePage
      title={`${name} has it all`}
      line="Every copy was read again and matches. Nothing was removed from this Mac."
      foot={
        <div className="flex items-center justify-between gap-2">
          {props.undoLink}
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
      <ErrorLine>{props.copyError}</ErrorLine>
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
