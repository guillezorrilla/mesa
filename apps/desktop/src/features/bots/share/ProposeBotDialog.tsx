import type { Bot } from '@mesa/core';
import { useId, useState } from 'react';
import { FactList } from '@/components/lists/FactList';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Checkbox } from '@/components/ui/checkbox';
import { Textarea } from '@/components/ui/textarea';
import { LibraryChange } from '@/features/library/proposal/LibraryChange';
import { ProposalDialog } from '@/features/library/proposal/ProposalDialog';
import { useProposalLook } from '@/features/library/proposal/useProposalLook';
import { useCall, useCommand } from '@/lib/calls/useCommand';
import { PlaceText } from '@/lib/place/PlaceText';
import { usePlace } from '@/lib/place/usePlace';
import { wordsOn } from '@/lib/place/words';
import { botLabel } from '../botName';
import type { Bots } from '../useBots';

/** A line of a bot's memory without its date, as others would read it (rust/mesa-core/src/bots/note/text.rs). */
const lessonOf = (line: string) => line.replace(/^\d{4}-\d{2}-\d{2}: /, '');

/**
 * A person's bot, or their change to one of the company's, as a pull request: they pick each part and
 * each lesson, and read the very file that would leave this Mac.
 */
export function ProposeBotDialog({ bots, bot }: { bots: Bots; bot: Bot }) {
  const call = useCall();
  const { machine } = usePlace();
  const memory = useCommand('bots.show', { name: bot.name }).data?.memory ?? [];
  const [parts, setParts] = useState<readonly string[]>([]);
  const [learned, setLearned] = useState<readonly string[]>([]);
  const [typed, setTyped] = useState('');
  const lessons = [...learned, typed.trim()].filter(Boolean).join('\n');
  const given = { bot: bot.name, parts, lessons };
  const looked = useProposalLook('library.proposeBotCheck', given);
  const { look, error, setError } = looked;
  const pick = (list: readonly string[], one: string, on: boolean) => {
    setError(undefined);
    return on ? [...list, one] : list.filter((each) => each !== one);
  };
  const facts = [...new Set(memory.map(lessonOf))].filter(
    (fact) => learned.includes(fact) || !look?.lessons.includes(fact),
  );
  return (
    <ProposalDialog
      ids={{
        dialog: 'propose-bot-dialog',
        send: 'propose-bot-send',
        sent: 'propose-bot-sent',
        fields: 'propose-bot',
      }}
      title={`Propose ${botLabel(bot.name)}${look ? ` to ${look.company}` : ''}`}
      description="It opens a pull request with what you pick, your reason and your name. Its memory, chats, reports, keys, Slack and project stay on this Mac."
      after={`When it is approved and merged there, everyone at ${look?.company ?? 'your company'} can have it. Your bot goes on as it is.`}
      why="Why is it good for others?"
      placeholder={`Change ${look?.item ?? bot.name}`}
      look={looked}
      blocked={!looked.fresh || look?.files.length === 0}
      send={(words) => look && call('library.proposeBot', { ...given, seen: look.id, ...words })}
      onClose={() => bots.closeDialog()}
    >
      <ErrorLine className="break-words">{error}</ErrorLine>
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
          <section aria-label={wordsOn('What leaves this Mac', machine)} className="space-y-2">
            <h3 className="font-medium text-sm">
              <PlaceText>What leaves this Mac</PlaceText>
            </h3>
            <LibraryChange files={look.files} />
          </section>
        </>
      )}
    </ProposalDialog>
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
