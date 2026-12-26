import type { CloudStand } from '@mesa/core';
import { type FormEvent, type ReactNode, useId, useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Notice } from '@/components/status/Notice';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import type { CloudCreate } from '@/lib/client/mesa/machines';
import { usePlace } from '@/lib/place/usePlace';
import { MachinePage } from '../dialog/MachinePage';
import { OutLink } from '../OutLink';
import { RulesNotice } from '../RulesNote';
import type { Making } from './useCloud';

export type Chosen = Pick<CloudCreate, 'place' | 'project' | 'billing'> & { name: string };

/** Step 2: its name, its place, and what holds or pays for it there. Nothing is made before Create. */
export function ChoosePage(props: {
  choices: CloudStand;
  chosen: Chosen;
  making: Making;
  onBack: () => void;
  onChange: (chosen: Chosen) => void;
}) {
  const { choices, chosen, making } = props;
  const { places = [], projects, billing = [] } = choices;
  const { known } = usePlace();
  const form = useId();
  const [wrong, setWrong] = useState<string>();
  const refused = making.stand?.why ? making.stand : undefined;
  const create = (event: FormEvent) => {
    event.preventDefault();
    const { name, project } = chosen;
    if (known?.machines.some((machine) => machine.name === name))
      setWrong(`${name} is in use. Choose another name.`);
    else
      making.create({
        ...chosen,
        billing: project ? undefined : chosen.billing || billing[0]?.id,
      });
  };
  const change = (next: Partial<Chosen>) => {
    setWrong(undefined);
    props.onChange({ ...chosen, ...next });
  };
  return (
    <MachinePage
      title={`Create a machine at ${making.cloud.short}`}
      line="Step 2 of 3"
      onBack={props.onBack}
      note="It costs money until you delete it. Create also installs Mesa on it, with tmux and git."
      out="Cancel"
      foot={
        <Button type="submit" form={form} disabled={making.busy}>
          {making.busy ? 'Starting...' : 'Create'}
        </Button>
      }
    >
      <form id={form} className="space-y-5" onSubmit={create} noValidate>
        <div className="grid gap-4 sm:grid-cols-2">
          <Field id="cloud-name" label="Name">
            <Input
              id="cloud-name"
              value={chosen.name}
              maxLength={40}
              autoComplete="off"
              spellCheck={false}
              aria-invalid={wrong ? true : undefined}
              aria-describedby="cloud-name-line"
              onChange={(event) => change({ name: event.target.value.trim() })}
            />
          </Field>
          <Field id="cloud-place" label="Place">
            <NativeSelect
              id="cloud-place"
              value={chosen.place ?? places[0]?.zone}
              onChange={(event) => change({ place: event.target.value })}
            >
              {places.map(({ zone, name }) => (
                <NativeSelectOption key={zone} value={zone}>
                  {name}
                </NativeSelectOption>
              ))}
            </NativeSelect>
          </Field>
        </div>
        <div id="cloud-name-line" className="empty:hidden">
          {wrong && <ErrorLine>{wrong}</ErrorLine>}
        </div>
        {projects && (
          <Field id="cloud-project" label="Google project">
            <NativeSelect
              id="cloud-project"
              value={chosen.project ?? ''}
              onChange={(event) => change({ project: event.target.value })}
            >
              <NativeSelectOption value="">
                A new one, only for this machine (recommended)
              </NativeSelectOption>
              {projects.map(({ id, name }) => (
                <NativeSelectOption key={id} value={id}>
                  {name === id ? id : `${name} (${id})`}
                </NativeSelectOption>
              ))}
            </NativeSelect>
            {chosen.project && (
              <Muted size="xs">
                Mesa turns on two Google services in it, Compute Engine and Identity-Aware Proxy,
                and adds a network only for this machine. What is there already stays as it is, and
                so does who has access.
              </Muted>
            )}
          </Field>
        )}
        {!chosen.project && billing.length > 1 && (
          <Field id="cloud-billing" label="Who pays">
            <NativeSelect
              id="cloud-billing"
              value={chosen.billing ?? billing[0]?.id}
              onChange={(event) => change({ billing: event.target.value })}
            >
              {billing.map(({ id, name }) => (
                <NativeSelectOption key={id} value={id}>
                  {`${name} (${id})`}
                </NativeSelectOption>
              ))}
            </NativeSelect>
          </Field>
        )}
      </form>
      <div className="flex items-center justify-between gap-3">
        <Muted size="xs" className="wrap-anywhere">
          Signed in as {choices.account}
        </Muted>
        <Button
          size="sm"
          variant="outline"
          className="shrink-0"
          disabled={making.busy}
          onClick={() => making.look({ signIn: true })}
        >
          Use another account
        </Button>
      </div>
      {!making.cloud.gateway && (
        <Muted size="xs">
          Only this Mac's address will reach it, over SSH. Mesa asks checkip.amazonaws.com which one
          that is.
        </Muted>
      )}
      <RulesNotice company={choices.company} />
      {(making.error || refused) && (
        <Notice
          title="It was not created"
          action={refused?.link && <OutLink link={refused.link} />}
        >
          {making.error?.message ?? refused?.message}
        </Notice>
      )}
    </MachinePage>
  );
}

const Field = (props: { id: string; label: string; children: ReactNode }) => (
  <div className="space-y-1.5">
    <Label htmlFor={props.id}>{props.label}</Label>
    {props.children}
  </div>
);
