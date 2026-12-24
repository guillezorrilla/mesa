import { PR_CLIS } from '@mesa/core/browser';
import { Check, Copy, Loader2, SquareTerminal } from 'lucide-react';
import type { ReactNode } from 'react';
import { PageHeader } from '@/components/layout/PageHeader';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';
import { NoOriginPanel } from './NoOriginPanel';
import { usePrSetup } from './usePrSetup';

type Step = { title: string; how: ReactNode; action?: ReactNode; done: boolean };

/**
 * Connects a project's PR provider: install its CLI with Homebrew, sign in (and, on Bitbucket,
 * add the Bitbucket token) in a terminal session running the command, then check by listing the
 * project's PRs. Install and sign-in are read from `mesa prs setup`, so leaving and coming back
 * resumes there.
 */
export function PrSetupScreen(props: { project: string; onSession: (id: string) => void }) {
  const {
    setup,
    row,
    busy,
    noBrew,
    connected,
    checked,
    inTerminal,
    connectIn,
    copy,
    install,
    check,
  } = usePrSetup(props.project, props.onSession);
  if (!row)
    return <Muted>{setup.busy || !setup.data ? 'Reading setup...' : 'Unknown project.'}</Muted>;
  if (row.elsewhere)
    return (
      <section data-testid="pr-setup-elsewhere" className="max-w-2xl space-y-5">
        <PageHeader title={`${props.project} is on another host`} />
        <Muted>
          Its <code>origin</code> is not on GitHub or Bitbucket, the two Mesa reads pull requests
          from.
        </Muted>
      </section>
    );
  if (!row.provider)
    return (
      <NoOriginPanel
        row={row}
        checking={setup.busy}
        onRun={(command) => void inTerminal(command)}
        onCheck={() => void setup.refresh()}
      />
    );
  const cli = PR_CLIS[row.provider];
  const connect = 'connect' in cli ? cli.connect : undefined;

  const command = (text: string) => (
    <span className="inline-flex items-center gap-1">
      <code className="font-mono text-xs text-foreground">{text}</code>
      <Button
        variant="ghost"
        size="icon-sm"
        aria-label={`Copy ${text}`}
        onClick={() => void copy(text)}
      >
        <Copy aria-hidden className="size-3" />
      </Button>
    </span>
  );

  // Listing the project proves every step, so a passed Check marks them all done.
  const proven = checked === 'ok';
  const steps: Step[] = [
    {
      title: `Install ${cli.cli}`,
      done: proven || row.state !== 'missing',
      how: noBrew ? (
        <>Homebrew is not installed. Run {command(cli.manual)} in Terminal, then press Check.</>
      ) : (
        <>Installs it with Homebrew.</>
      ),
      // Without Homebrew, Install would only fail again: checking for the CLI is the next step.
      action: noBrew ? (
        <Button size="sm" disabled={setup.busy} onClick={() => void setup.refresh()}>
          {setup.busy && <Loader2 aria-hidden className="animate-spin" />}Check again
        </Button>
      ) : (
        <Button size="sm" disabled={busy} onClick={() => void install(cli.cli)}>
          {busy && <Loader2 aria-hidden className="animate-spin" />}Install
        </Button>
      ),
    },
    {
      title: `Sign in to ${connect ? 'Atlassian' : cli.name}`,
      done: proven || row.state === 'ready',
      how: (
        <>
          Opens a terminal running <code className="font-mono text-foreground">{cli.signIn}</code>.
          Finish in the browser, then come back and press Check.
        </>
      ),
      action: (
        <span className="flex gap-2">
          <Button size="sm" onClick={() => void inTerminal(cli.signIn)}>
            <SquareTerminal aria-hidden />
            Open terminal
          </Button>
          <Button
            size="sm"
            variant="outline"
            disabled={setup.busy}
            onClick={() => void setup.refresh()}
          >
            Check
          </Button>
        </span>
      ),
    },
    ...(connect
      ? [
          {
            title: `Connect ${cli.name}`,
            done: proven || connected,
            how: (
              <>
                Opens a terminal running{' '}
                <code className="font-mono text-foreground">{connect}</code> to add your {cli.name}{' '}
                token.
              </>
            ),
            action: (
              <Button size="sm" onClick={() => void connectIn(connect)}>
                <SquareTerminal aria-hidden />
                Open terminal
              </Button>
            ),
          },
        ]
      : []),
    {
      title: 'Check access',
      done: proven,
      how:
        checked === undefined || checked === 'ok' ? (
          <>Reads {props.project}'s open PRs.</>
        ) : (
          <span className="text-state-failed">{checked}</span>
        ),
      action: (
        <Button size="sm" disabled={busy} onClick={() => void check(cli.cli)}>
          Check
        </Button>
      ),
    },
  ];
  const current = steps.findIndex((step) => !step.done);
  return (
    <section data-testid="pr-setup" className="max-w-2xl space-y-5">
      <PageHeader title={`Connect ${cli.name}`} />
      <Muted>
        {props.project} lives on {cli.name}. Mesa reads its PRs with the {cli.cli} CLI. Other
        projects keep working while you set this up.
      </Muted>
      {current === -1 ? (
        <p className="rounded-lg bg-state-idle/10 px-4 py-3 text-sm font-medium">
          {cli.name} is connected. {props.project}'s PRs are in Reviews.
        </p>
      ) : null}
      <ol className="divide-y rounded-lg border bg-card">
        {steps.map((step, i) => (
          <li
            key={step.title}
            data-testid="pr-setup-step"
            data-state={step.done ? 'done' : i === current ? 'current' : 'later'}
            className={cn(
              'grid grid-cols-[auto_1fr_auto] items-center gap-x-3 gap-y-1 p-4',
              i > current && current !== -1 && 'text-muted-foreground',
            )}
          >
            <span
              className={cn(
                'flex size-6 items-center justify-center rounded-full border text-xs',
                step.done && 'border-state-idle bg-state-idle text-background',
                i === current && 'border-state-working text-state-working',
              )}
            >
              {step.done ? <Check aria-hidden className="size-3" /> : i + 1}
            </span>
            <span className="text-sm font-medium">{step.title}</span>
            <span>
              {step.done ? (
                <span className="text-xs font-medium text-state-idle">Done</span>
              ) : i === current ? (
                step.action
              ) : null}
            </span>
            <span className="col-start-2 text-xs text-muted-foreground">{step.how}</span>
          </li>
        ))}
      </ol>
    </section>
  );
}
