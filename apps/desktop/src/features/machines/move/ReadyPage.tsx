import { use, useState } from 'react';
import { Working } from '@/components/status/Working';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useAct } from '@/lib/calls/useAct';
import { usePlace } from '@/lib/place/usePlace';
import { askMac } from '../askMac';
import { MachinePage } from '../dialog/MachinePage';
import { HoldContext } from '../dialog/useHold';
import { RulesNote } from '../RulesNote';
import { LookAgain } from '../setup/LookAgain';
import { TrustAsk } from '../setup/TrustAsk';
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
  const { first } = use(HoldContext);
  const [failed, setFailed] = useState<string>();
  const step = (id: string) => setup?.steps.find((each) => each.id === id);
  const works = ['mesa', 'tools', 'stay'].every((id) => step(id)?.state === 'done');
  const empty = step('vault')?.state !== 'done';
  const agents = agentsOf(setup?.steps);
  const trust = step('trust');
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
  // While its work can still be brought, going without it is a way out, far from the main button.
  const without = empty ? (
    <Button variant="outline" disabled={acting} onClick={() => first(start)}>
      {acting ? 'Starting...' : 'Start empty'}
    </Button>
  ) : (
    !moved &&
    onOpen && (
      <Button variant="outline" disabled={acting} onClick={() => first(leave)}>
        Open {name}
      </Button>
    )
  );
  return (
    <MachinePage
      title={moved ? `${name} has your work` : `${name} is connected`}
      line={
        moved
          ? 'Sign in to an agent, and your sessions can go on.'
          : 'Sign in to an agent, and bring your work.'
      }
      error={failed}
      aside={
        works && (
          <>
            {moved && (
              <Button variant="outline" onClick={() => first(props.onMore)}>
                Copy more
              </Button>
            )}
            {without}
          </>
        )
      }
      out={works && !moved ? 'Not now' : 'Close'}
      foot={
        works &&
        (moved ? (
          !empty &&
          onOpen && (
            <Button disabled={acting} onClick={() => first(leave)}>
              Open {name}
            </Button>
          )
        ) : (
          <Button disabled={acting || !choice.ready} onClick={() => first(props.onCopy)}>
            {choice.whole ? 'Copy everything' : 'Copy these'}
          </Button>
        ))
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
              steps={agents}
              onDone={look}
            />
          </section>
          {trust?.state === 'todo' && agents.some(({ state }) => state === 'done') && (
            <TrustAsk machine={name} step={trust} onDone={look} />
          )}
          {!moved && <BringWork name={name} choice={choice} />}
        </>
      )}
    </MachinePage>
  );
}
