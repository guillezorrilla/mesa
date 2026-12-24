import { useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Working } from '@/components/status/Working';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useAct } from '@/lib/calls/useAct';
import { usePlace } from '@/lib/place/usePlace';
import { askMac } from '../askMac';
import { MachinePage } from '../dialog/MachinePage';
import { RulesNote } from '../RulesNote';
import { LookAgain } from '../setup/LookAgain';
import type { useSetup } from '../setup/useSetup';
import { AgentRows } from '../signIn/AgentRows';
import { agentsOf } from '../signIn/agents';
import { BringWork } from './BringWork';
import type { useChoice } from './useChoice';

/** A connected machine: the agents to sign in to, and the work to bring to it. */
export function ReadyPage(props: {
  name: string;
  state: ReturnType<typeof useSetup>;
  choice: ReturnType<typeof useChoice>;
  /** It has this Mac's work, and is the one in use. */
  moved: boolean;
  /** Chooses again, for what ended or came since. */
  onMore: () => void;
  onCopy: () => void;
  /** Goes on with a machine that Mesa is not on, or not all of it. */
  onConnect: () => void;
  /** Shows the machine; none while the window shows it already. */
  onOpen: (() => void) | undefined;
  onClose: () => void;
}) {
  const { name, moved, choice, onOpen, onClose } = props;
  const { setup, error, looking, look } = props.state;
  const { mac, known, changed } = usePlace();
  const { acting, act } = useAct();
  const [failed, setFailed] = useState<string>();
  const step = (id: string) => setup?.steps.find((each) => each.id === id);
  const works = ['mesa', 'tools', 'stay'].every((id) => step(id)?.state === 'done');
  const empty = step('vault')?.state !== 'done';
  const leave = onOpen ?? onClose;
  const start = () =>
    void act(async () => {
      setFailed(undefined);
      const made = await askMac(mac, 'machines.vault.new', { name });
      if (!made.ok) setFailed(made.error.message);
      else {
        changed(name);
        leave();
      }
      return undefined;
    });
  const open = (
    <Button variant={moved ? 'default' : 'outline'} disabled={acting} onClick={leave}>
      {onOpen ? `Open ${name}` : 'Close'}
    </Button>
  );
  return (
    <MachinePage
      title={moved ? `${name} has your work` : `${name} is connected`}
      line={
        moved
          ? 'Sign in to an agent, and your sessions can go on.'
          : 'Sign in to an agent, and bring your work.'
      }
      foot={
        works && (
          <>
            <ErrorLine>{failed}</ErrorLine>
            <div className="flex justify-end gap-2">
              {moved && (
                <Button variant="outline" onClick={props.onMore}>
                  Copy more
                </Button>
              )}
              {empty ? (
                <Button variant="outline" disabled={acting} onClick={start}>
                  {acting ? 'Starting' : 'Start empty'}
                </Button>
              ) : (
                open
              )}
              {!moved && (
                <Button disabled={acting || !choice.ready} onClick={props.onCopy}>
                  {choice.whole ? 'Copy everything' : 'Copy these'}
                </Button>
              )}
            </div>
          </>
        )
      }
    >
      <RulesNote company={known?.company} />
      <LookAgain error={error} looking={looking} onLook={() => void look()} />
      {!setup && !error && <Working>Looking at what {name} has.</Working>}
      {setup && !works && (
        <div className="space-y-2">
          <Muted>{name} does not have all that Mesa needs there yet.</Muted>
          <Button size="sm" onClick={props.onConnect}>
            Go on connecting
          </Button>
        </div>
      )}
      {works && (
        <>
          <section aria-label="Sign in to an agent" className="space-y-2">
            <h3 className="font-medium text-sm">Sign in to an agent</h3>
            <AgentRows
              machine={name}
              terminal={setup?.terminal ?? ''}
              steps={agentsOf(setup?.steps)}
              onDone={look}
            />
          </section>
          {!moved && <BringWork name={name} choice={choice} />}
        </>
      )}
    </MachinePage>
  );
}
