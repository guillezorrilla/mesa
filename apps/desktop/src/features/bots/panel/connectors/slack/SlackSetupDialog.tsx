import type { SlackPerson, SlackStatus } from '@mesa/core';
import { ExternalLink as LinkIcon } from 'lucide-react';
import { type ReactNode, useRef, useState } from 'react';
import { ActionDialog } from '@/components/ActionDialog';
import { CopyField } from '@/components/CopyField';
import { ExternalLink } from '@/components/ExternalLink';
import { Muted } from '@/components/Muted';
import { NumberedStep } from '@/components/NumberedStep';
import { useToast, warningOf } from '@/components/Toast';
import { Button, buttonVariants } from '@/components/ui/button';
import { useAct } from '@/lib/useAct';
import { useCall, useCommand } from '@/lib/useCommand';
import { SetupClicks } from './SetupClicks';
import { TokenField } from './TokenField';
import { type Step, useSetupSteps } from './useSetupSteps';
import { WhoField } from './WhoField';

const APPS = 'https://api.slack.com/apps';

/** A page of Slack's, opened in the browser. */
function SlackPage({ href, children }: { href: string; children: ReactNode }) {
  return (
    <ExternalLink href={href} className={buttonVariants({ size: 'sm' })}>
      <LinkIcon aria-hidden /> {children}
    </ExternalLink>
  );
}

/**
 * Connects Slack one step at a time: each opens the Slack page it is about and says what to click
 * there. The two tokens are only ever in their inputs, which are emptied as they are sent.
 */
export function SlackSetupDialog(props: {
  slack: SlackStatus;
  onConnected: () => Promise<unknown>;
  onClose: () => void;
}) {
  const { slack } = props;
  const manifest = useCommand('slack.manifest');
  const call = useCall();
  const toast = useToast();
  const { act, acting } = useAct();
  const [me, setMe] = useState(slack.connected ? slack.me : '');
  const [people, setPeople] = useState<readonly SlackPerson[]>();
  const [page, setPage] = useState(APPS);
  const [failure, setFailure] = useState<string>();
  const asked = useRef(0);
  const steps = useSetupSteps({
    again: slack.connected,
    loaded: `${manifest.data !== undefined} ${people?.length}`,
  });

  /** The bot token is here: it says who is in the workspace, so the person only picks a name. */
  const meet = async (bot: string) => {
    setFailure(undefined);
    steps.finish('bot');
    if (me) return;
    asked.current += 1;
    const turn = asked.current;
    setPeople(undefined);
    const found = await call('slack.people', { bot });
    if (turn !== asked.current) return;
    setPeople(found.ok ? found.data : []);
    if (found.ok || found.error.code !== 'usage') return;
    setFailure(`${found.error.message}. Copy it again.`);
    steps.reopen('bot');
  };
  const connect = (form: HTMLFormElement) => {
    const input = (name: string) => form.elements.namedItem(name) as HTMLInputElement;
    const [app, bot] = [input('app'), input('bot')];
    const sent = { app: app.value.trim(), bot: bot.value.trim(), me };
    for (const token of [app, bot]) token.value = '';
    void act(async () => {
      setFailure(undefined);
      const result = await call('slack.connect', sent);
      if (!result.ok) {
        setFailure(`${result.error.message}. Paste both tokens again.`);
        steps.reopen('app', ['bot']);
        return undefined;
      }
      await props.onConnected();
      props.onClose();
      const { team, listenerError } = result.data;
      if (listenerError) toast(`Mesa does not listen yet: ${listenerError}`);
      else toast(`Connected to ${team.name}`, 'confirmation');
      return warningOf(result.data);
    });
  };

  const step = (name: Step, title: string, body: ReactNode) => (
    <NumberedStep
      n={steps.number(name)}
      title={title}
      // Mesa cannot check Delayed Events, so it never says they are on.
      done={steps.passed(name) && name !== 'delayed'}
      action={
        steps.passed(name) && (
          <Button
            type="button"
            size="xs"
            variant="ghost"
            className="-my-1 text-muted-foreground"
            aria-label={`Change: ${title}`}
            disabled={acting}
            onClick={() => steps.show(name)}
          >
            Change
          </Button>
        )
      }
    >
      {/* Hidden and not gone: a token is only in its input. */}
      <div data-step={name} hidden={steps.open !== name}>
        <div className="grid justify-items-start gap-3 *:max-w-full [&>:has(input)]:w-full">
          {body}
        </div>
      </div>
    </NumberedStep>
  );
  const next = (name: Step, label: string) => (
    <Button type="button" size="sm" variant="outline" onClick={() => steps.finish(name)}>
      {label}
    </Button>
  );
  return (
    <ActionDialog
      testId="slack-setup"
      size="wide"
      title={slack.connected ? 'Reconnect Slack' : 'Connect Slack'}
      description="You make a small Slack app of your own, about 5 minutes, once. Its tokens stay in this Mac's Keychain."
      note={steps.progress}
      submit={{
        label: acting ? 'Checking...' : 'Check and connect',
        testId: 'slack-connect',
        disabled: acting || !steps.ready,
      }}
      onSubmit={connect}
      onCancel={props.onClose}
    >
      <ol ref={steps.list} className="grid gap-4">
        {step(
          'create',
          'Create the app',
          manifest.data && (
            <>
              <SetupClicks>
                <li>Open Slack with the button below, and sign in if it asks</li>
                <li>
                  Pick your workspace, then <b>Next</b>
                </li>
                <li>
                  Mesa filled in the rest: press <b>Next</b> if it shows, then <b>Create</b>
                </li>
              </SetupClicks>
              <div className="flex flex-wrap gap-2">
                <SlackPage href={manifest.data.link}>Open Slack</SlackPage>
                {next('create', 'I created it')}
              </div>
              <details className="w-full text-muted-foreground text-xs">
                <summary className="cursor-pointer rounded-sm outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring">
                  The page came up empty? Paste this manifest there
                </summary>
                <div className="mt-2 text-foreground">
                  <CopyField multiline value={manifest.data.manifest.trimEnd()} />
                </div>
              </details>
            </>
          ),
        )}
        {step(
          'app',
          'Copy the app token',
          <>
            <SetupClicks>
              <li>
                On your app's page, <b>Basic Information</b>, scroll down to <b>App-Level Tokens</b>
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
            <TokenField
              name="app"
              label="app token"
              prefix="xapp-"
              disabled={acting}
              onGiven={(token) => {
                // It names its app, so the next steps can open that app's own pages.
                const app = /^xapp-\d+-(A[A-Z0-9]+)-/.exec(token)?.[1];
                setPage(app ? `${APPS}/${encodeURIComponent(app)}` : APPS);
                setFailure(undefined);
                steps.finish('app');
              }}
            />
            <Muted size="xs">
              Closed the page? <ExternalLink href={APPS}>Open your Slack apps</ExternalLink> and
              pick it.
            </Muted>
          </>,
        )}
        {step(
          'delayed',
          'Keep what is sent while this Mac is away',
          <>
            <SetupClicks>
              <li>
                Open <b>Event Subscriptions</b> with the button below
              </li>
              <li>
                Turn on <b>Delayed Events</b>, then <b>Save Changes</b>
              </li>
            </SetupClicks>
            <div className="flex flex-wrap gap-2">
              <SlackPage href={page === APPS ? APPS : `${page}/event-subscriptions`}>
                Open Event Subscriptions
              </SlackPage>
              {next('delayed', 'Next')}
            </div>
            <Muted size="xs">
              Without it, a message sent while this Mac is away for more than about 6 minutes is
              lost. Mesa cannot check it.
            </Muted>
          </>,
        )}
        {step(
          'bot',
          'Install it, and copy the bot token',
          <>
            <SetupClicks>
              <li>
                Open <b>OAuth & Permissions</b> with the button below
              </li>
              <li>
                Press <b>Install to</b> your workspace, then <b>Allow</b>
              </li>
              <li>
                Copy the <b>Bot User OAuth Token</b>, and paste it here
              </li>
            </SetupClicks>
            <SlackPage href={page === APPS ? APPS : `${page}/oauth`}>
              Open OAuth & Permissions
            </SlackPage>
            <TokenField
              name="bot"
              label="bot token"
              prefix="xoxb-"
              disabled={acting}
              onGiven={(token) => void meet(token)}
            />
          </>,
        )}
        {step(
          'me',
          'Which one is you?',
          <>
            <Muted>Only you can ask your bots, until you add other people.</Muted>
            <WhoField
              key={String(people !== undefined)}
              people={slack.connected ? (people ?? []) : people}
              me={me}
              disabled={acting}
              onPick={(id) => {
                setMe(id);
                steps.finish('me');
              }}
            />
          </>,
        )}
        {step(
          'invite',
          'Invite it to a channel',
          <>
            <Muted>In Slack, send this in each channel where you want to ask your bots.</Muted>
            <div className="w-full">
              <CopyField value={`/invite @${(slack.connected && slack.bot.name) || 'Mesa'}`} />
            </div>
          </>,
        )}
      </ol>
      {failure && (
        <p role="alert" className="text-destructive text-xs">
          {failure}
        </p>
      )}
    </ActionDialog>
  );
}
