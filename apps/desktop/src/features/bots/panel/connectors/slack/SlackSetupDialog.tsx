import type { SlackStatus } from '@mesa/core';
import { ExternalLink as LinkIcon } from 'lucide-react';
import { type ReactNode, useEffect, useRef } from 'react';
import { CopyField } from '@/components/controls/CopyField';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { RetryAlert } from '@/components/status/RetryAlert';
import { Working } from '@/components/status/Working';
import { StepStack } from '@/components/steps/StepStack';
import { Muted } from '@/components/text/Muted';
import { Button, buttonVariants } from '@/components/ui/button';
import { useCommand } from '@/lib/calls/useCommand';
import { SetupClicks } from './SetupClicks';
import { TokenField } from './TokenField';
import { APPS, idsOf, type Step, useSlackSetup } from './useSlackSetup';
import { WhoField } from './WhoField';

const TITLES: Record<Step, string> = {
  create: 'Create your Slack app',
  app: 'Copy the app token',
  delayed: 'Keep messages while your Mac sleeps',
  bot: 'Install it, and copy the bot token',
  me: 'Which one is you?',
  invite: 'Invite it to a channel',
};

/** A page of Slack's, opened in the browser. */
function SlackPage({ href, children }: { href: string; children: ReactNode }) {
  return (
    <ExternalLink href={href} className={buttonVariants({ size: 'sm', variant: 'secondary' })}>
      <LinkIcon aria-hidden /> {children}
    </ExternalLink>
  );
}

/**
 * Connects Slack, one step open at a time: each opens the Slack page it is about and says what to
 * click there. The two tokens are only ever in their inputs, which are emptied as they are sent.
 */
export function SlackSetupDialog(props: {
  slack: SlackStatus;
  onConnected: () => Promise<unknown>;
  onClose: () => void;
}) {
  const { slack } = props;
  const manifest = useCommand('slack.manifest');
  const {
    steps,
    at,
    reached,
    step,
    last,
    given,
    setGood,
    me,
    setMe,
    people,
    page,
    failure,
    acting,
    go,
    next,
  } = useSlackSetup(props);
  const body = useRef<HTMLDivElement>(null);
  const linked = manifest.data !== undefined;
  // biome-ignore lint/correctness/useExhaustiveDependencies: each step gives its first control the focus, once it has one that is not disabled.
  useEffect(() => {
    const first = `[data-step=${step}] :is(input, a, button)`;
    body.current?.querySelector<HTMLElement>(first)?.focus();
  }, [step, linked, acting]);

  const pages: Record<Step, ReactNode> = {
    create: manifest.data ? (
      <>
        <SlackPage href={manifest.data.link}>Open Slack</SlackPage>
        <SetupClicks>
          <li>Sign in if it asks, and pick your workspace</li>
          <li>
            Press <b>Next</b>, then <b>Create</b>. Mesa filled in the rest
          </li>
          <li>Come back here and press Next</li>
        </SetupClicks>
        <details className="w-full text-muted-foreground text-xs">
          <summary className="cursor-pointer rounded-sm outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring">
            The page came up empty? Paste this manifest there
          </summary>
          <div className="mt-2 text-foreground">
            <CopyField multiline value={manifest.data.manifest.trimEnd()} />
          </div>
        </details>
      </>
    ) : manifest.error && !manifest.busy ? (
      <RetryAlert
        className="w-full"
        title="Mesa could not prepare the app"
        message={manifest.error.message}
        onRetry={() => void manifest.refresh()}
      />
    ) : (
      <Working>Preparing the app.</Working>
    ),
    app: (
      <>
        <SetupClicks>
          <li>
            On your app's page in Slack, scroll down to <b>App-Level Tokens</b>
          </li>
          <li>
            Press <b>Generate Token and Scopes</b>, and type any name
          </li>
          <li>
            Press <b>Add Scope</b>, pick <b>connections:write</b>, then <b>Generate</b>
          </li>
          <li>
            Press <b>Copy</b>, and paste it here
          </li>
        </SetupClicks>
        <TokenField name="app" disabled={acting} onGood={(is) => setGood('app', is)} />
        <Muted size="xs">
          Closed the page? <ExternalLink href={APPS}>Open your Slack apps</ExternalLink> and pick
          it.
        </Muted>
      </>
    ),
    delayed: (
      <>
        <SlackPage href={page === APPS ? APPS : `${page}/event-subscriptions`}>
          Open Event Subscriptions
        </SlackPage>
        <SetupClicks>
          <li>
            Turn on <b>Delayed Events</b>
          </li>
          <li>
            Press <b>Save Changes</b>
          </li>
        </SetupClicks>
        <Muted size="xs">
          Without it, a message sent while this Mac is away for more than about 6 minutes is lost.
          Mesa cannot check it.
        </Muted>
      </>
    ),
    bot: (
      <>
        <SlackPage href={page === APPS ? APPS : `${page}/oauth`}>
          Open OAuth & Permissions
        </SlackPage>
        <SetupClicks>
          <li>
            Press <b>Install to</b> your workspace, then <b>Allow</b>
          </li>
          <li>
            Copy the <b>Bot User OAuth Token</b>, and paste it here
          </li>
        </SetupClicks>
        <TokenField name="bot" disabled={acting} onGood={(is) => setGood('bot', is)} />
      </>
    ),
    me: (
      <>
        <Muted>Only you can ask your bots, until you add other people.</Muted>
        <WhoField key={idsOf(people)} people={people} me={me} disabled={acting} onPick={setMe} />
      </>
    ),
    invite: (
      <>
        <Muted>In Slack, send this in each channel where you want to ask your bots.</Muted>
        <div className="w-full">
          <CopyField value={`/invite @${(slack.connected && slack.bot.name) || 'Mesa'}`} />
        </div>
      </>
    ),
  };
  return (
    <ActionDialog
      testId="slack-setup"
      size="medium"
      setup
      dirty={reached > 0}
      title="Connect Slack"
      description={
        slack.connected
          ? "Slack needs new tokens. They stay in this Mac's Keychain."
          : "About 5 minutes, once. The tokens stay in this Mac's Keychain."
      }
      error={failure}
      aside={
        at > 0 && (
          <Button type="button" variant="outline" disabled={acting} onClick={() => go(at - 1)}>
            Back
          </Button>
        )
      }
      submit={{
        label: acting ? 'Checking...' : last ? 'Check and connect' : 'Next',
        testId: 'slack-next',
        disabled: acting || !given,
      }}
      onSubmit={next}
      // While it connects, closing would not stop it.
      onCancel={() => !acting && props.onClose()}
    >
      <div ref={body} className={steps.length > 3 ? 'min-h-[33rem]' : 'min-h-[27rem]'}>
        <StepStack
          at={at}
          onOpen={go}
          parts={steps.map((name, index) => ({
            id: name,
            title: TITLES[name],
            done: index < reached,
            opens: index <= reached && !acting,
            body: <div className="grid justify-items-start gap-4 *:max-w-full">{pages[name]}</div>,
          }))}
        />
      </div>
    </ActionDialog>
  );
}
