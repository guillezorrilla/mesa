import type { GoogleStand } from '@mesa/core';
import { type FormEvent, type ReactNode, useId, useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { usePlace } from '@/lib/place/usePlace';
import { MachinePage } from '../dialog/MachinePage';
import { OutLink } from '../OutLink';
import { RulesNotice } from '../RulesNote';
import type { Google } from './GooglePage';

export type Chosen = { name: string; place?: string; project?: string; billing?: string };

/** Step 2: its name, its place, and the project it is in. Nothing is made before Create. */
export function ChoosePage(props: {
  choices: GoogleStand;
  typed: Chosen | undefined;
  google: Google;
  onBack: () => void;
  onCreate: (chosen: Chosen) => void;
}) {
  const { choices, google } = props;
  const { places = [], projects = [], billing = [] } = choices;
  const { known } = usePlace();
  const form = useId();
  const [chosen, setChosen] = useState<Chosen>(props.typed ?? { name: choices.name ?? '' });
  const [wrong, setWrong] = useState<string>();
  const refused = google.stand?.why ? google.stand : undefined;
  const create = (event: FormEvent) => {
    event.preventDefault();
    const { name, project } = chosen;
    if (!/^[a-z]([a-z0-9-]*[a-z0-9])?$/.test(name))
      setWrong('A name has small letters, digits and dashes, and starts with a letter.');
    else if (known?.machines.some((machine) => machine.name === name))
      setWrong(`${name} is in use. Choose another name.`);
    else
      props.onCreate({
        ...chosen,
        ...(!project && { billing: chosen.billing || billing[0]?.id || '' }),
      });
  };
  const change = (next: Partial<Chosen>) => {
    setWrong(undefined);
    setChosen({ ...chosen, ...next });
  };
  return (
    <MachinePage
      title="Create a machine at Google"
      line="Step 2 of 3"
      onBack={props.onBack}
      foot={
        <div className="flex items-center justify-between gap-3">
          <Muted size="xs">
            It costs money until you delete it. Create also installs Mesa on it, with tmux and git.
          </Muted>
          <Button type="submit" form={form} disabled={google.busy}>
            {google.busy ? 'Starting' : 'Create'}
          </Button>
        </div>
      }
    >
      <form id={form} className="space-y-5" onSubmit={create} noValidate>
        <div className="grid gap-4 sm:grid-cols-2">
          <Field id="google-name" label="Name">
            <Input
              id="google-name"
              value={chosen.name}
              maxLength={40}
              autoComplete="off"
              autoCapitalize="off"
              spellCheck={false}
              aria-invalid={wrong ? true : undefined}
              aria-describedby="google-name-line"
              onChange={(event) => change({ name: event.target.value.trim() })}
            />
          </Field>
          <Field id="google-place" label="Place">
            <NativeSelect
              id="google-place"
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
        <div id="google-name-line" className="empty:hidden">
          {wrong && <ErrorLine>{wrong}</ErrorLine>}
        </div>
        <Field id="google-project" label="Google project">
          <NativeSelect
            id="google-project"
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
              Mesa turns on two Google services in it, Compute Engine and Identity-Aware Proxy, and
              adds a network only for this machine. What is there already stays as it is, and so
              does who has access.
            </Muted>
          )}
        </Field>
        {!chosen.project && billing.length > 1 && (
          <Field id="google-billing" label="Who pays">
            <NativeSelect
              id="google-billing"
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
          size="xs"
          variant="ghost"
          disabled={google.busy}
          onClick={() => google.look({ signIn: true })}
        >
          Use another account
        </Button>
      </div>
      <RulesNotice company={choices.company} />
      <ErrorLine className="wrap-anywhere">{google.error?.message ?? refused?.message}</ErrorLine>
      {refused?.link && <OutLink link={refused.link} />}
    </MachinePage>
  );
}

const Field = (props: { id: string; label: string; children: ReactNode }) => (
  <div className="space-y-1.5">
    <Label htmlFor={props.id}>{props.label}</Label>
    {props.children}
  </div>
);
