import type { MachineMovePlan } from '@mesa/core';
import { formatBytes, upperFirst } from '@mesa/core/browser';
import { useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Working } from '@/components/status/Working';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { MoveList } from '@/features/profile/move/MoveList';
import { NOT_ENDED } from '@/features/profile/move/moveWords';
import { useAct } from '@/lib/calls/useAct';
import type { MachineMoveChoice } from '@/lib/client/mesa/machineMoves';
import { usePlace } from '@/lib/place/usePlace';
import { askMac } from '../askMac';
import { RowGroup } from '../dialog/RowGroup';
import { MoveRow } from './MoveRow';
import { connectLine } from './moveText';

/** What of a choice stays on this Mac, and what is good to know of what goes: read on a press, before any copy. */
export function StaysNotes({ name, choice }: { name: string; choice: MachineMoveChoice }) {
  const { mac } = usePlace();
  const { acting, act } = useAct();
  const [read, setRead] = useState<{ plan?: MachineMovePlan; error?: string }>();
  const look = () =>
    void act(async () => {
      setRead(undefined);
      const answer = await askMac(mac, 'machines.moves.plan', { name, ...choice });
      setRead(answer.ok ? { plan: answer.data } : { error: answer.error.message });
      return undefined;
    });
  const plan = read?.plan;
  if (acting)
    return <Working>Mesa reads every file first. Large projects take a few minutes.</Working>;
  if (!plan)
    return (
      <>
        <ErrorLine>{read?.error}</ErrorLine>
        <Button variant="link" className="h-auto px-0 text-xs" onClick={look}>
          See what stays here, and what is good to know
        </Button>
      </>
    );
  return (
    <div className="space-y-4 pt-2">
      <Muted size="xs" className="tabular-nums">
        {formatBytes(plan.bytes)} to copy, {formatBytes(plan.free)} free on {name}
      </Muted>
      {plan.careful.length > 0 && (
        <RowGroup title="Goes, and good to know">
          {plan.careful.map(({ key, title, why }) => (
            <MoveRow key={`${key} ${why}`} title={title} line={`${upperFirst(why)}.`} />
          ))}
        </RowGroup>
      )}
      <RowGroup title="Stays on this Mac">
        {plan.asks.map(({ key, title, why }) => (
          <MoveRow
            key={key}
            title={title}
            line={`${upperFirst(why)}. Mesa asks you before it copies this.`}
          />
        ))}
        {plan.running.map(({ key, title }) => (
          <MoveRow key={key} title={title} line={`${upperFirst(NOT_ENDED)}.`} />
        ))}
        {plan.clashes.map(({ key, title, why }) => (
          <MoveRow
            key={key}
            title={title}
            line={`${upperFirst(why)}. Nothing there is written over.`}
          />
        ))}
        {plan.vault.state === 'own' && (
          <MoveRow title="Notes" line={`${name} has a vault of its own, in ${plan.vault.at}.`} />
        )}
        <MoveRow title="Keys and sign-ins" line={connectLine(name, plan.connect)} />
      </RowGroup>
      <MoveList name="Also stays" items={plan.stays} />
      {plan.notes.map((note) => (
        <Muted key={note} size="xs">
          {upperFirst(note)}.
        </Muted>
      ))}
    </div>
  );
}
