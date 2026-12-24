import type { MachineMovePlan } from '@mesa/core';
import { formatBytes, upperFirst } from '@mesa/core/browser';
import { useEffect, useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Working } from '@/components/status/Working';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { MoveList } from '@/features/profile/move/MoveList';
import { listed } from '@/features/profile/move/moveWords';
import type { MachineMoveChoice } from '@/lib/client/mesa/machineMoves';
import { usePlace } from '@/lib/place/usePlace';
import { MachinePage } from '../dialog/MachinePage';
import { NO_ANSWER } from '../machineWords';
import { RulesNotice } from '../RulesNote';
import { MoveBar } from './MoveBar';
import { MoveGroup } from './MoveGroup';
import { MoveRow } from './MoveRow';
import { MoveTick } from './MoveTick';
import { going, idOf } from './moveText';

/** What goes, what the person decides and what stays, before anything is copied. */
export function CheckStep(props: {
  name: string;
  choice: MachineMoveChoice;
  /** What stopped the last copy before it began. */
  error: string | undefined;
  onBack: () => void;
  onCopy: (take: string[]) => void;
}) {
  const { name, choice } = props;
  const { mac, known } = usePlace();
  const [read, setRead] = useState<{ plan?: MachineMovePlan; error?: string }>();
  const [take, setTake] = useState([...choice.take]);
  const [round, setRound] = useState(0);
  const { projects, without } = choice;
  // biome-ignore lint/correctness/useExhaustiveDependencies: `round` asks for it again.
  useEffect(() => {
    let current = true;
    setRead(undefined);
    void mac
      ?.call('machines.moves.plan', { name, projects, without, take: [] })
      .catch(() => undefined)
      .then((answer) => {
        if (!current) return;
        if (answer?.ok) setRead({ plan: answer.data });
        else setRead({ error: answer?.error.message ?? NO_ANSWER });
      });
    return () => {
      current = false;
    };
  }, [mac, name, projects, without, round]);
  const plan = read?.plan;
  const asked = plan?.asks.map(({ key }) => key) ?? [];
  const rows = plan ? going(plan) : [];
  return (
    <MachinePage
      title={plan ? `Ready to copy to ${name}` : `Checking what goes to ${name}`}
      line="The originals stay on this Mac."
      foot={
        <>
          <RulesNotice company={plan?.company ?? known?.company} />
          <div className="flex items-center justify-end gap-2">
            {plan && (
              <Muted size="xs" className="mr-auto tabular-nums">
                {formatBytes(plan.bytes)} to copy, {formatBytes(plan.free)} free on {name}
              </Muted>
            )}
            <Button variant="outline" onClick={props.onBack}>
              Previous
            </Button>
            <Button
              disabled={!plan?.fits || !rows.length}
              onClick={() => props.onCopy(take.filter((key) => asked.includes(key)))}
            >
              Copy to {name}
            </Button>
          </div>
        </>
      }
    >
      <MoveBar at={2} />
      {!read?.error && <ErrorLine>{props.error}</ErrorLine>}
      {!read && (
        <Working>
          Mesa reads every file that goes and looks at {name}. Large projects take a few minutes.
        </Working>
      )}
      {read?.error && (
        <div className="space-y-2">
          <ErrorLine>{read.error}</ErrorLine>
          <Button size="sm" variant="outline" onClick={() => setRound(round + 1)}>
            Check again
          </Button>
        </div>
      )}
      {plan && (
        <>
          {!plan.fits && (
            <ErrorLine>
              {name} has no room for all of it. Go back and leave something out.
            </ErrorLine>
          )}
          {rows.length > 0 ? (
            <MoveGroup title="Goes">
              {rows.map(({ key, title, line }) => (
                <MoveRow key={key} title={title} line={line} />
              ))}
            </MoveGroup>
          ) : (
            <Muted>Nothing of what you chose can go.</Muted>
          )}
          {plan.careful.length > 0 && (
            <MoveGroup title="Goes, and good to know">
              {plan.careful.map(({ key, title, why }) => (
                <MoveRow key={`${key} ${why}`} title={title} line={`${upperFirst(why)}.`} />
              ))}
            </MoveGroup>
          )}
          {plan.asks.length > 0 && (
            <MoveGroup title="You decide">
              {plan.asks.map(({ key, title, why }) => (
                <MoveTick
                  key={key}
                  id={idOf(key)}
                  title={title}
                  line={`${upperFirst(why)}. It stays here unless you tick it.`}
                  on={take.includes(key)}
                  onChange={(on) =>
                    setTake(on ? [...take, key] : take.filter((own) => own !== key))
                  }
                />
              ))}
            </MoveGroup>
          )}
          <MoveGroup title="Stays on this Mac">
            {plan.running.map(({ key, title }) => (
              <MoveRow key={key} title={title} line="It still runs. Copy again when it ends." />
            ))}
            {plan.clashes.map(({ key, title, why }) => (
              <MoveRow
                key={key}
                title={title}
                line={`${upperFirst(why)}. Nothing there is written over.`}
              />
            ))}
            {plan.vault.state === 'own' && (
              <MoveRow title="Vault" line={`${name} has one of its own, in ${plan.vault.at}.`} />
            )}
            <MoveRow
              title="Keys and sign-ins"
              line={
                plan.connect.length
                  ? `To connect again on ${name}: ${listed(plan.connect)}.`
                  : `${name} has sign-ins of its own.`
              }
            />
          </MoveGroup>
          <MoveList name="Also stays" items={plan.stays} />
          {plan.notes.map((note) => (
            <Muted key={note} size="xs">
              {upperFirst(note)}.
            </Muted>
          ))}
        </>
      )}
    </MachinePage>
  );
}
