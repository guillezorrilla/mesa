import { type FormEvent, useRef, useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { usePlace } from '@/lib/place/usePlace';
import { GoRow } from '../dialog/GoRow';
import type { PageProps } from '../dialog/MachineDialog';
import { MachinePage } from '../dialog/MachinePage';
import { RowGroup } from '../dialog/RowGroup';
import { CLOUDS } from '../guide/clouds';
import { keptDraft } from '../guide/draft';
import { RulesNotice } from '../RulesNote';
import { useFreeHosts } from './useFreeHosts';

/** Add machine: one field for a machine the person has, the names of their SSH config, and the clouds. */
export function StartPage({ onView }: PageProps) {
  const { known } = usePlace();
  const free = useFreeHosts();
  const field = useRef<HTMLInputElement>(null);
  const [error, setError] = useState<string>();
  const kept = keptDraft();
  const unfinished = known?.machines.find((machine) => machine.google?.at)?.name;
  const connect = (event: FormEvent) => {
    event.preventDefault();
    const to = field.current?.value.trim();
    if (!to) setError('Write the address first, for example ubuntu@203.0.113.10.');
    else onView({ view: 'connect', to });
  };
  return (
    <MachinePage title="Add a machine" line="Its sessions go on while this Mac sleeps.">
      <form className="space-y-2" onSubmit={connect} noValidate>
        <label htmlFor="machine-to" className="block font-medium text-sm">
          Connect to one you have
        </label>
        <div className="flex gap-2">
          <Input
            ref={field}
            id="machine-to"
            placeholder="user@address"
            autoFocus
            autoComplete="off"
            autoCapitalize="off"
            spellCheck={false}
            aria-invalid={error ? true : undefined}
            aria-describedby="machine-to-line"
            onChange={() => setError(undefined)}
          />
          <Button type="submit">Connect</Button>
        </div>
        <div id="machine-to-line">
          <ErrorLine>{error}</ErrorLine>
          {!error && <Muted size="xs">Any Ubuntu computer you can sign in to.</Muted>}
        </div>
        <RulesNotice company={known?.company} />
      </form>
      {free.length > 0 && (
        <RowGroup title="From your SSH config">
          {free.map((name) => (
            <GoRow key={name} title={name} onGo={() => onView({ view: 'connect', to: name })} />
          ))}
        </RowGroup>
      )}
      <RowGroup title="Or create a new one">
        <GoRow
          title="Google Cloud"
          line={
            unfinished ? `Go on with ${unfinished} where it stopped` : 'Mesa creates it for you'
          }
          onGo={() => onView({ view: 'google', ...(unfinished && { name: unfinished }) })}
        />
        {CLOUDS.map(({ id, name }) => (
          <GoRow
            key={id}
            title={name}
            line={
              kept?.cloud === id && kept.values.name
                ? `Go on with ${kept.values.name} where you left it`
                : undefined
            }
            onGo={() => onView({ view: 'guide', cloud: id })}
          />
        ))}
      </RowGroup>
    </MachinePage>
  );
}
