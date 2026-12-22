import type { Bot, BotProposalLook } from '@mesa/core';
import { useEffect, useId, useState } from 'react';
import { ActionDialog } from '@/components/ActionDialog';
import { ExternalLink } from '@/components/ExternalLink';
import { FactList } from '@/components/FactList';
import { Muted } from '@/components/Muted';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { LibraryChange } from '@/features/library/LibraryChange';
import { useAct } from '@/lib/useAct';
import { useCall, useCommand } from '@/lib/useCommand';
import { useDebouncedValue } from '@/lib/useDebouncedValue';
import { botLabel } from '../botName';
import type { Bots } from '../useBots';

/** A line of a bot's memory without its date, as others would read it (rust/mesa-core/src/bots/note_text.rs). */
const lessonOf = (line: string) => line.replace(/^\d{4}-\d{2}-\d{2}: /, '');

/**
 * A person's bot, or their change to one of the company's, as a pull request: they pick each part and
 * each lesson, and read the very file that would leave this Mac.
 */
export function ProposeBotDialog({ bots, bot }: { bots: Bots; bot: Bot }) {
  const call = useCall();
  const { act, acting } = useAct();
  const memory = useCommand('bots.show', { name: bot.name }).data?.memory ?? [];
  const [parts, setParts] = useState<readonly string[]>([]);
  const [learned, setLearned] = useState<readonly string[]>([]);
  const [typed, setTyped] = useState('');
  const [title, setTitle] = useState('');
  const [why, setWhy] = useState('');
  const [looks, setLooks] = useState(0);
  const [read, setRead] = useState<{ of: string; look: BotProposalLook }>();
  const [error, setError] = useState<string>();
  const [sent, setSent] = useState<{ number: number; url: string }>();
  const lessons = [...learned, typed.trim()].filter(Boolean).join('\n');
  const wanted = JSON.stringify({ bot: bot.name, parts, lessons, looks });
  const asked = useDebouncedValue(wanted, 200);
  useEffect(() => {
    let current = true;
    const { looks: _, ...picked } = JSON.parse(asked);
    void call('library.proposeBotCheck', picked).then((reply) => {
      if (!current) return;
      if (reply.ok) setRead({ of: asked, look: reply.data });
      else setError(reply.error.message);
    });
    return () => {
      current = false;
    };
  }, [call, asked]);
  const look = read?.look;
  const close = () => bots.closeDialog();
  if (sent)
    return (
      <ActionDialog
        testId="propose-bot-sent"
        title={`Pull request ${sent.number} is open`}
        description={`When it is approved and merged there, everyone at ${look?.company ?? 'your company'} can have it. Your bot goes on as it is.`}
        finished
        submit={{ label: 'Done', testId: 'propose-bot-done', disabled: false }}
        onSubmit={close}
        onCancel={close}
      >
        <ExternalLink href={sent.url}>{sent.url}</ExternalLink>
      </ActionDialog>
    );
  const send = () =>
    act(async () => {
      if (!look) return undefined;
      setError(undefined);
      const given = { bot: bot.name, parts, lessons, seen: look.id, title, why };
      const reply = await call('library.proposeBot', given);
      if (reply.ok) setSent(reply.data);
      else {
        setError(reply.error.message);
        // What was read may have changed since: it is shown again before it can be sent.
        setLooks((n) => n + 1);
      }
      return undefined;
    });
  const pick = (list: readonly string[], one: string, on: boolean) => {
    setError(undefined);
    return on ? [...list, one] : list.filter((each) => each !== one);
  };
  const facts = [...new Set(memory.map(lessonOf))].filter(
    (fact) => learned.includes(fact) || !look?.lessons.includes(fact),
  );
  return (
    <ActionDialog
      testId="propose-bot-dialog"
      title={`Propose ${botLabel(bot.name)}${look ? ` to ${look.company}` : ''}`}
      description="It opens a pull request with what you pick, your reason and your name. Its memory, chats, reports, keys, Slack and project stay on this Mac."
      size="list"
      note="Whoever can open the library can read it, for good."
      submit={{
        label: acting ? 'Sending...' : 'Open the pull request',
        testId: 'propose-bot-send',
        disabled: acting || !why.trim() || read?.of !== wanted || look?.files.length === 0,
      }}
      onSubmit={() => void send()}
      onCancel={close}
    >
      {error && (
        <p role="alert" className="break-words text-destructive text-sm">
          {error}
        </p>
      )}
      {!look && !error && <Muted>Comparing...</Muted>}
      {look && (
        <>
          <section aria-label="What to send" className="space-y-2 text-sm">
            <h3 className="font-medium">
              {look.new ? 'Its purpose goes along. What else?' : 'What of your changes?'}
            </h3>
            {look.parts.length === 0 && (
              <Muted>
                {look.new ? 'It has nothing else to share.' : 'It is as the library has it.'}
              </Muted>
            )}
            {look.parts.map((part) => (
              <Tick
                key={part.part}
                label={part.title}
                on={parts.includes(part.part)}
                onTick={(on) => setParts(pick(parts, part.part, on))}
              >
                <FactList
                  wide
                  facts={[
                    ['Yours', part.yours ?? 'None'],
                    [look.company, part.theirs ?? (look.new ? undefined : 'None')],
                  ]}
                />
                {part.newer && (
                  <p className="text-state-waiting text-xs">
                    {look.company} changed this since. Yours would take the place of the newer one.
                  </p>
                )}
              </Tick>
            ))}
          </section>
          <section aria-label="Lessons" className="space-y-2 text-sm">
            <h3 className="font-medium">What it learned that others can use</h3>
            {facts.map((fact) => (
              <Tick
                key={fact}
                label={fact}
                on={learned.includes(fact)}
                onTick={(on) => setLearned(pick(learned, fact, on))}
              />
            ))}
            <Textarea
              aria-label="Other lessons"
              rows={2}
              placeholder="Anything else, one fact a line"
              value={typed}
              onChange={({ target }) => {
                setError(undefined);
                setTyped(target.value);
              }}
            />
          </section>
          <section aria-label="What leaves this Mac" className="space-y-2">
            <h3 className="font-medium text-sm">What leaves this Mac</h3>
            <LibraryChange files={look.files} />
          </section>
        </>
      )}
      <div className="grid gap-1.5">
        <Label htmlFor="propose-bot-title">What it changes, in one line</Label>
        <Input
          id="propose-bot-title"
          maxLength={100}
          placeholder={`Change ${look?.item ?? bot.name}`}
          value={title}
          onChange={({ target }) => setTitle(target.value)}
        />
      </div>
      <div className="grid gap-1.5">
        <Label htmlFor="propose-bot-why">Why is it good for others?</Label>
        <Textarea
          id="propose-bot-why"
          rows={3}
          value={why}
          onChange={({ target }) => setWhy(target.value)}
        />
      </div>
    </ActionDialog>
  );
}

function Tick(props: {
  label: string;
  on: boolean;
  onTick: (on: boolean) => void;
  children?: React.ReactNode;
}) {
  const id = useId();
  return (
    <div className="flex items-start gap-2.5">
      <Checkbox
        id={id}
        className="mt-0.5"
        checked={props.on}
        onCheckedChange={(on) => props.onTick(on === true)}
      />
      <div className="min-w-0 flex-1 space-y-1">
        <label htmlFor={id} className="break-words">
          {props.label}
        </label>
        {props.children}
      </div>
    </div>
  );
}
