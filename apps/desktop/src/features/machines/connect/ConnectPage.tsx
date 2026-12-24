import type { MachineConnect } from '@mesa/core';
import { type FormEvent, type ReactNode, useId, useRef, useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { StepLine } from '@/components/steps/StepLine';
import type { StepState } from '@/components/steps/StepMark';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { MachinePage } from '../dialog/MachinePage';
import { InstallTerminal } from './InstallTerminal';
import { useConnect } from './useConnect';

const STEPS = ['reach', 'trust', 'sign-in', 'install', 'check'] as const;

/** Connects a machine step by step, and stops at what only the person can give. */
export function ConnectPage(props: {
  to: string;
  onBack: () => void;
  onDone: (name: string) => void;
  onClose: () => void;
}) {
  const { stand, error, busy, go } = useConnect(props.to, props.onDone);
  /** The install that runs in the window, or ran: each press starts a new one. */
  const [install, setInstall] = useState({ run: 0, open: false });
  const [typed, setTyped] = useState(false);
  const works = busy || install.open;
  const to = stand?.to ?? props.to;
  // A name of the SSH config has its own trust and sign-in.
  const own = to.includes('@');
  const at = stand?.at === 'done' ? STEPS.length : STEPS.indexOf(stand?.at ?? 'reach');
  const stateOf = (index: number): StepState => {
    if (index !== at) return index < at ? 'done' : 'todo';
    if (works) return 'now';
    if (error) return 'failed';
    return stand?.needs ? 'asks' : stand ? 'failed' : 'now';
  };
  const lines: Record<(typeof STEPS)[number], readonly [title: string, done?: string]> = {
    reach: [`Reach ${to.split('@').at(-1)}`],
    trust: ['Trust this machine', own ? 'You trust it' : 'Your SSH config has it'],
    'sign-in': [
      'Sign in',
      !own
        ? 'With the key you use'
        : `Mesa has a key of its own for it.${typed ? ' Your password was not kept.' : ''}`,
    ],
    install: ['Install Mesa on it', 'With tmux and git. Sessions go on after you sign out.'],
    check: ['Check that all works'],
  };
  const again = (
    <Button size="sm" variant="outline" onClick={() => go()}>
      Try again
    </Button>
  );
  return (
    <MachinePage
      title={`Connecting ${stand?.name ?? to}`}
      line="Mesa does the work and stops only when it needs you."
      onBack={props.onBack}
      foot={
        <div className="flex justify-end">
          <Button variant="outline" onClick={props.onClose}>
            Cancel
          </Button>
        </div>
      }
    >
      <ul className="space-y-4" aria-live="polite">
        {STEPS.map((step, index) => {
          const [title, done] = lines[step];
          const state = stateOf(index);
          return (
            <StepLine key={step} state={state} title={title} line={state === 'done' && done}>
              {state === 'failed' && (
                <>
                  <ErrorLine className="[overflow-wrap:anywhere]">
                    {error ?? stand?.message}
                  </ErrorLine>
                  {again}
                </>
              )}
              {state === 'asks' && stand?.needs === 'yes' && (
                <Trust stand={stand} onYes={(trust) => go({ trust })} />
              )}
              {state === 'asks' && stand?.needs === 'password' && (
                <Password
                  wrong={stand.why ? stand.message : undefined}
                  onGive={(password) => {
                    setTyped(true);
                    go({ password });
                  }}
                />
              )}
              {step === 'install' && index === at && stand?.command && (
                <Install
                  stand={stand}
                  waits={state === 'asks'}
                  again={install.run > 0}
                  onRun={() => setInstall({ run: install.run + 1, open: true })}
                >
                  {install.run > 0 && (
                    <InstallTerminal
                      key={install.run}
                      machine={stand.name}
                      onExit={() => {
                        setInstall({ ...install, open: false });
                        go();
                      }}
                    />
                  )}
                </Install>
              )}
            </StepLine>
          );
        })}
      </ul>
    </MachinePage>
  );
}

function Trust({ stand, onYes }: { stand: MachineConnect; onYes: (fingerprint: string) => void }) {
  const { message, fingerprint } = stand;
  return (
    <>
      <p className="text-sm">{message}</p>
      <Code>{fingerprint}</Code>
      <Button size="sm" onClick={() => fingerprint && onYes(fingerprint)}>
        Trust and go on
      </Button>
    </>
  );
}

function Password(props: { wrong: string | undefined; onGive: (password: string) => void }) {
  const field = useRef<HTMLInputElement>(null);
  const id = useId();
  const give = (event: FormEvent) => {
    event.preventDefault();
    const input = field.current;
    const password = input?.value;
    if (!input || !password) return;
    // Out of the page at once.
    input.value = '';
    props.onGive(password);
  };
  return (
    <form className="space-y-2" onSubmit={give}>
      <Label htmlFor={id} className="font-normal">
        Your password on that machine
      </Label>
      <div className="flex gap-2">
        <Input ref={field} id={id} type="password" autoFocus autoComplete="off" required />
        <Button type="submit">Sign in</Button>
      </div>
      <ErrorLine>{props.wrong}</ErrorLine>
      <Muted size="xs">Asked once. Mesa makes a key and uses that from now on.</Muted>
    </form>
  );
}

function Install(props: {
  stand: MachineConnect;
  waits: boolean;
  /** It ran before, and something is still left. */
  again: boolean;
  onRun: () => void;
  children: ReactNode;
}) {
  return (
    <>
      <Muted size="xs">{props.stand.message}</Muted>
      <Code>{props.stand.command}</Code>
      {props.children}
      {props.waits && (
        <>
          {props.again && <ErrorLine>It did not finish. What it said is above.</ErrorLine>}
          <Button size="sm" onClick={props.onRun}>
            {props.again ? 'Try again' : 'Run it'}
          </Button>
        </>
      )}
    </>
  );
}

const Code = ({ children }: { children: ReactNode }) => (
  <pre className="select-text whitespace-pre-wrap wrap-anywhere rounded-md bg-muted px-3 py-2 font-mono text-xs">
    {children}
  </pre>
);
