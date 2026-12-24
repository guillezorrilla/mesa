import { type FormEvent, useEffect, useRef, useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { usePlace } from '@/lib/place/usePlace';
import { GoRow, GoRows } from '../dialog/GoRows';
import type { PageProps } from '../dialog/MachineDialog';
import { MachinePage } from '../dialog/MachinePage';
import { CLOUDS } from '../guide/clouds';
import { keptDraft } from '../guide/draft';
import { RulesNotice } from '../RulesNote';

const EXAMPLE = 'for example ubuntu@203.0.113.10.';

/** Add machine: one field for a machine the person has, the names of their SSH config, and the clouds. */
export function StartPage({ onView }: PageProps) {
  const { mac, known } = usePlace();
  const field = useRef<HTMLInputElement>(null);
  const [error, setError] = useState<string>();
  const [hosts, setHosts] = useState<string[]>([]);
  useEffect(() => {
    // Without the names the field is still there, and takes one.
    void mac
      ?.call('machines.hosts')
      .catch(() => undefined)
      .then((read) => read?.ok && setHosts(read.data));
  }, [mac]);
  const taken = known?.machines.map(({ alias }) => alias) ?? [];
  const free = hosts.filter((host) => !taken.includes(host));
  const kept = keptDraft();
  const connect = (event: FormEvent) => {
    event.preventDefault();
    const to = field.current?.value.trim();
    if (!to) setError(`Write the address first, ${EXAMPLE}`);
    else if (!to.includes('@') && !hosts.includes(to))
      setError(`Write it as user@address, ${EXAMPLE}`);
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
        <GoRows title="From your SSH config">
          {free.map((name) => (
            <GoRow key={name} title={name} onGo={() => onView({ view: 'connect', to: name })} />
          ))}
        </GoRows>
      )}
      <GoRows title="Or create a new one">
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
      </GoRows>
    </MachinePage>
  );
}
