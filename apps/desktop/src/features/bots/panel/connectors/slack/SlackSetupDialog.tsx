import type { SlackPerson, SlackStatus } from '@mesa/core';
import { ArrowLeft, ExternalLink as LinkIcon } from 'lucide-react';
import { type ReactNode, useEffect, useRef, useState } from 'react';
import { CopyField } from '@/components/controls/CopyField';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { useToast, warningOf } from '@/components/status/Toast';
import { StepBar } from '@/components/steps/StepBar';
import { Muted } from '@/components/text/Muted';
import { Button, buttonVariants } from '@/components/ui/button';
import { useAct } from '@/lib/calls/useAct';
import { useCall, useCommand } from '@/lib/calls/useCommand';
import { SetupClicks } from './SetupClicks';
import { TokenField, type TokenName } from './TokenField';
import { WhoField } from './WhoField';

const APPS = 'https://api.slack.com/apps';
const STEPS = ['create', 'app', 'delayed', 'bot', 'me', 'invite'] as const;
type Step = (typeof STEPS)[number];
/** All that is left to give when the app is there and set up. */
const TOKENS: readonly Step[] = ['app', 'bot'];
/** After a refusal, which can be about who the person is too. */
const AGAIN: readonly Step[] = [...TOKENS, 'me'];
const idsOf = (people: readonly SlackPerson[]) => people.map(({ id }) => id).join();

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
 * Connects Slack one step a page: each opens the Slack page it is about and says what to click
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
  const [steps, setSteps] = useState<readonly Step[]>(slack.connected ? TOKENS : STEPS);
  const [at, setAt] = useState(0);
  const step = steps[at] ?? 'app';
  const last = at === steps.length - 1;
  const [good, setGood] = useState<Record<TokenName, boolean>>({ app: false, bot: false });
  const [me, setMe] = useState(slack.connected ? slack.me : '');
  const [people, setPeople] = useState<readonly SlackPerson[]>([]);
  const [page, setPage] = useState(APPS);
  const [failure, setFailure] = useState<string>();
  const body = useRef<HTMLDivElement>(null);
  const linked = manifest.data !== undefined;
  // biome-ignore lint/correctness/useExhaustiveDependencies: each page gives its first control the focus, once it has one that is not disabled.
  useEffect(() => {
    const first = `[data-step=${step}] :is(input, a, button)`;
    body.current?.querySelector<HTMLElement>(first)?.focus();
  }, [step, linked, acting]);

  const go = (to: number) => {
    setFailure(undefined);
    setAt(to);
  };
  const connect = async (app: HTMLInputElement, bot: HTMLInputElement) => {
    const sent = { app: app.value.trim(), bot: bot.value.trim(), me };
    for (const token of [app, bot]) token.value = '';
    setGood({ app: false, bot: false });
    const result = await call('slack.connect', sent);
    if (!result.ok) {
      setSteps(AGAIN);
      setAt(0);
      setFailure(`${result.error.message}. Paste both tokens again.`);
      return undefined;
    }
    await props.onConnected();
    props.onClose();
    const { team, listenerError } = result.data;
    if (listenerError) toast(`Mesa does not listen yet: ${listenerError}`);
    else toast(`Connected to ${team.name}`, 'confirmation');
    return warningOf(result.data);
  };
  const next = (form: HTMLFormElement) =>
    void act(async () => {
      const token = (name: TokenName) => form.elements.namedItem(name) as HTMLInputElement;
      setFailure(undefined);
      if (last) return connect(token('app'), token('bot'));
      if (step === 'app') {
        // It names its app, so the next steps can open that app's own pages.
        const app = /^xapp-\d+-(A[A-Z0-9]+)-/.exec(token('app').value.trim())?.[1];
        setPage(app ? `${APPS}/${encodeURIComponent(app)}` : APPS);
      }
      if (step === 'bot') {
        // It says who is in the workspace, so the person only picks a name.
        const found = await call('slack.people', { bot: token('bot').value.trim() });
        if (!found.ok && found.error.code === 'usage') {
          setFailure(`${found.error.message}. Copy it again.`);
          return undefined;
        }
        const listed = found.ok ? found.data : [];
        // Another workspace's token: who they were in the last one is no one here.
        if (idsOf(listed) !== idsOf(people) && !listed.some(({ id }) => id === me)) setMe('');
        setPeople(listed);
      }
      setAt(at + 1);
      return undefined;
    });

  const pages: Record<Step, ReactNode> = {
    create: manifest.data && (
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
        <TokenField
          name="app"
          disabled={acting}
          onGood={(is) => setGood((now) => ({ ...now, app: is }))}
        />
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
        <TokenField
          name="bot"
          disabled={acting}
          onGood={(is) => setGood((now) => ({ ...now, bot: is }))}
        />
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
  const given = step === 'app' || step === 'bot' ? good[step] : step !== 'me' || me !== '';
  return (
    <ActionDialog
      testId="slack-setup"
      size="wide"
      title={TITLES[step]}
      description={
        slack.connected
          ? "Slack needs new tokens. They stay in this Mac's Keychain."
          : "Connect Slack: about 5 minutes, once. Its tokens stay in this Mac's Keychain."
      }
      note={
        at > 0 && (
          <Button
            type="button"
            variant="ghost"
            className="-ml-3 text-foreground"
            disabled={acting}
            onClick={() => go(at - 1)}
          >
            <ArrowLeft aria-hidden /> Back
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
      <StepBar at={at + 1} of={steps.length} />
      <div ref={body} className="min-h-56">
        {STEPS.map((name) => (
          // Hidden and not gone: a token is only in its input.
          <div key={name} data-step={name} hidden={name !== step}>
            <div className="grid justify-items-start gap-4 *:max-w-full">{pages[name]}</div>
          </div>
        ))}
        {failure && (
          <p role="alert" className="mt-3 text-destructive text-xs">
            {failure}
          </p>
        )}
      </div>
    </ActionDialog>
  );
}
