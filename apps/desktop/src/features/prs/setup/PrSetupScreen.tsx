import { PR_CLIS } from '@mesa/core/browser';
import { Copy, Loader2, SquareTerminal } from 'lucide-react';
import type { ReactNode } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { PageHeader } from '@/components/layout/PageHeader';
import { CenteredState } from '@/components/status/CenteredState';
import { Notice } from '@/components/status/Notice';
import { RetryState } from '@/components/status/RetryState';
import { Working } from '@/components/status/Working';
import { NumberedStep } from '@/components/steps/NumberedStep';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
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
  if (!row) {
    if (setup.error && !setup.busy)
      return (
        <RetryState
          title="The setup could not be read"
          message={setup.error.message}
          onRetry={() => void setup.refresh()}
        />
      );
    return setup.busy || !setup.data ? (
      <div className="flex min-h-full items-center justify-center">
        <Working>Reading the setup</Working>
      </div>
    ) : (
      <CenteredState title="Unknown project" message={`Mesa has no project ${props.project}.`} />
    );
  }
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
      <IconButton label={`Copy ${text}`} icon={Copy} onClick={() => void copy(text)} />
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
          <Button
            size="sm"
            variant="outline"
            disabled={setup.busy}
            onClick={() => void setup.refresh()}
          >
            Check
          </Button>
          <Button size="sm" onClick={() => void inTerminal(cli.signIn)}>
            <SquareTerminal aria-hidden />
            Open terminal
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
          <Notice title={`Mesa could not read ${props.project}'s pull requests`}>{checked}</Notice>
        ),
      action: (
        <Button size="sm" disabled={busy} onClick={() => void check(cli.cli)}>
          {busy && <Loader2 aria-hidden className="animate-spin" />}
          {checked === undefined || checked === 'ok' ? 'Check' : 'Try again'}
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
      <ol className="space-y-6 rounded-lg border bg-card p-4">
        {steps.map((step, i) => (
          <NumberedStep
            key={step.title}
            n={i + 1}
            title={step.title}
            done={step.done}
            action={i === current && step.action}
          >
            <div className="text-muted-foreground text-sm">{step.how}</div>
          </NumberedStep>
        ))}
      </ol>
    </section>
  );
}
