import type { SlackStatus } from '@mesa/core';
import { ExternalLink as LinkIcon } from 'lucide-react';
import { type ComponentProps, useEffect, useRef, useState } from 'react';
import { ActionDialog } from '@/components/ActionDialog';
import { CopyField } from '@/components/CopyField';
import { ExternalLink } from '@/components/ExternalLink';
import { NumberedStep } from '@/components/NumberedStep';
import { useToast, warningOf } from '@/components/Toast';
import { Button, buttonVariants } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { useAct } from '@/lib/useAct';
import { useCall, useCommand } from '@/lib/useCommand';

const STEPS = ['create', 'app', 'bot', 'me', 'invite'] as const;
type Step = (typeof STEPS)[number];
/** What each field takes: the two tokens by their prefix, and a member id. */
const TAKES = {
  app: /^xapp-\S+$/,
  bot: /^xoxb-\S+$/,
  me: /^[UW][A-Z0-9]{2,29}$/,
} as const;
type FieldStep = keyof typeof TAKES;

/**
 * Connects Slack in five steps on one page: a finished one is checked and folds, and the next gets
 * the focus. The two tokens are only ever in their inputs, which are emptied as they are sent.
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
  // Again, its app is there, the person is known and it is in its channels.
  const before: readonly Step[] = slack.connected ? ['create', 'me', 'invite'] : [];
  const [done, setDone] = useState<ReadonlySet<Step>>(new Set(before));
  const [folded, setFolded] = useState<ReadonlySet<Step>>(new Set(before));
  const [failure, setFailure] = useState<string>();
  // An object, so the same step can be focused twice.
  const [focus, setFocus] = useState<{ step: Step | 'submit' }>({
    step: slack.connected ? 'app' : 'create',
  });
  const linked = manifest.data !== undefined;
  const list = useRef<HTMLOListElement>(null);
  useEffect(() => {
    // Until it is read, there is no link to focus.
    if (focus.step === 'create' && !linked) return;
    const form = list.current?.closest('form');
    form
      ?.querySelector<HTMLElement>(
        focus.step === 'submit'
          ? '[type=submit]'
          : `[data-step=${focus.step}] :is(input, a, button)`,
      )
      ?.focus();
  }, [focus, linked]);

  const mark = (step: Step, is: boolean) =>
    setDone((all) => new Set(STEPS.filter((each) => (each === step ? is : all.has(each)))));
  const fold = (step: Step, is: boolean) =>
    setFolded((all) => new Set(STEPS.filter((each) => (each === step ? is : all.has(each)))));
  /** `step` is finished: it folds, and the next one that is not gets the focus. */
  const finish = (step: Step) => {
    mark(step, true);
    fold(step, true);
    const next = STEPS.find((each) => each !== step && each !== 'invite' && !done.has(each));
    setFocus({ step: next ?? 'submit' });
  };
  const ready = done.has('app') && done.has('bot') && done.has('me');

  const connect = (form: HTMLFormElement) => {
    const input = (step: FieldStep) => form.elements.namedItem(step) as HTMLInputElement;
    const [app, bot, me] = [input('app'), input('bot'), input('me')];
    const sent = { app: app.value.trim(), bot: bot.value.trim(), me: me.value.trim() };
    for (const token of [app, bot]) token.value = '';
    void act(async () => {
      setFailure(undefined);
      const result = await call('slack.connect', sent);
      if (!result.ok) {
        setFailure(result.error.message);
        for (const step of ['app', 'bot'] as const) {
          mark(step, false);
          fold(step, false);
        }
        setFocus({ step: 'app' });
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

  const step = (name: Step, title: string, line?: string) => ({
    n: STEPS.indexOf(name) + 1,
    title,
    line,
    done: done.has(name),
    action: folded.has(name) && (
      <Button
        type="button"
        size="xs"
        variant="ghost"
        className="-my-1 text-muted-foreground"
        aria-label={`Change: ${title}`}
        disabled={acting}
        onClick={() => {
          fold(name, false);
          setFocus({ step: name });
        }}
      >
        Change
      </Button>
    ),
  });
  const field = (name: FieldStep, label: string, more: ComponentProps<typeof Input>) => (
    <div data-step={name} hidden={folded.has(name)}>
      <Input
        name={name}
        aria-label={label}
        autoComplete="off"
        spellCheck={false}
        disabled={acting}
        onChange={({ target, nativeEvent }) => {
          const good = TAKES[name].test(target.value.trim());
          const pasted = (nativeEvent as InputEvent).inputType === 'insertFromPaste';
          if (good && pasted) finish(name);
          else mark(name, good);
        }}
        onBlur={({ relatedTarget }) =>
          // On to another field, not to the button, which must not move under the pointer.
          done.has(name) && relatedTarget instanceof HTMLInputElement && fold(name, true)
        }
        onKeyDown={(event) => {
          if (event.key !== 'Enter' || ready) return;
          event.preventDefault();
          if (done.has(name)) finish(name);
        }}
        {...more}
      />
    </div>
  );
  return (
    <ActionDialog
      testId="slack-setup"
      size="wide"
      title={slack.connected ? 'Reconnect Slack' : 'Connect Slack'}
      description="About 5 minutes, once for this Mac. Tokens go to the Keychain, and Mesa listens from here: no cloud."
      note={`${done.size} of ${STEPS.length} done`}
      submit={{
        label: acting ? 'Checking...' : 'Check and connect',
        testId: 'slack-connect',
        disabled: acting || !ready,
      }}
      onSubmit={connect}
      onCancel={props.onClose}
    >
      <ol ref={list} className="grid gap-5">
        <NumberedStep
          {...step('create', 'Create the app', 'Opens Slack with the settings filled in.')}
        >
          <div data-step="create" hidden={folded.has('create')} className="space-y-2">
            {manifest.data && (
              <>
                <ExternalLink
                  href={manifest.data.link}
                  className={buttonVariants({ size: 'sm', variant: 'outline' })}
                  onClick={() => finish('create')}
                >
                  <LinkIcon aria-hidden /> Create the app in Slack
                </ExternalLink>
                <details className="text-muted-foreground text-xs">
                  <summary className="cursor-pointer rounded-sm outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring">
                    Or paste its manifest yourself
                  </summary>
                  <div className="mt-2 text-foreground">
                    <CopyField
                      multiline
                      value={manifest.data.manifest.trimEnd()}
                      onCopied={() => mark('create', true)}
                    />
                  </div>
                </details>
              </>
            )}
          </div>
          {/* Stays when the step folds: Mesa cannot check it, so nothing here says it is done. */}
          <p className="text-muted-foreground text-xs">
            Then, in the app's settings, Event Subscriptions, turn on{' '}
            <strong className="font-medium text-foreground">Delayed Events</strong>: without it, a
            mention sent while this Mac is away for more than about 6 minutes is lost. Mesa cannot
            check it.
          </p>
        </NumberedStep>
        <NumberedStep
          {...step(
            'app',
            'App token',
            'Basic Information, App-Level Tokens, with connections:write.',
          )}
        >
          {field('app', 'App token', { type: 'password', placeholder: 'xapp-...' })}
        </NumberedStep>
        <NumberedStep
          {...step(
            'bot',
            'Install it, then copy the Bot token',
            'OAuth & Permissions, Install to Workspace.',
          )}
        >
          {field('bot', 'Bot token', { type: 'password', placeholder: 'xoxb-...' })}
        </NumberedStep>
        <NumberedStep
          {...step('me', 'Your member id', 'Your Slack profile, the three dots, Copy member ID.')}
        >
          {field('me', 'Your member id', {
            placeholder: 'U...',
            defaultValue: slack.connected ? slack.me : '',
          })}
        </NumberedStep>
        <NumberedStep
          {...step('invite', 'Invite it to a channel', 'Send this in each channel it should hear.')}
        >
          <div data-step="invite" hidden={folded.has('invite')}>
            <CopyField
              value={`/invite @${(slack.connected && slack.bot.name) || 'Mesa'}`}
              onCopied={() => mark('invite', true)}
            />
          </div>
        </NumberedStep>
      </ol>
      {failure && (
        <p role="alert" className="text-destructive text-xs">
          {failure}. Paste both tokens again.
        </p>
      )}
    </ActionDialog>
  );
}
