import type { Bot, BotMemory, MemoryEvery } from '@mesa/core';
import { useId } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Spinner } from '@/components/status/Spinner';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { useScheduler } from '@/features/automations/scheduler/useScheduler';
import { useChange } from '@/lib/calls/useChange';
import { useNow } from '@/lib/time/useNow';
import { BotScheduler } from '../../BotScheduler';
import { stamp } from '../../when';
import { upkeepWords } from './memoryWords';

const EVERY: readonly [MemoryEvery, string][] = [
  ['off', 'Off'],
  ['nightly', 'Every night'],
  ['weekly', 'Every week'],
];

/** How often the bot's memory is tidied, how the last time went, and Tidy now. */
export function MemoryUpkeep(props: {
  bot: Bot;
  memory: BotMemory;
  onChanged: () => Promise<unknown>;
  /** Shows what the last one changed. */
  onReview: () => void;
}) {
  const { bot, memory } = props;
  const { name } = bot;
  const { every, last } = memory.upkeep;
  const now = useNow();
  const id = useId();
  const scheduler = useScheduler();
  const setting = useChange(props.onChanged);
  // Apart from the rest of the page: a tidy-up takes a minute, and the lines can be changed meanwhile.
  const tidy = useChange(props.onChanged);
  const words = upkeepWords(memory, now);
  return (
    <section aria-labelledby={id} className="space-y-2">
      <div className="flex flex-wrap items-center gap-2">
        <h3 id={id} className="min-w-24 flex-1 font-medium text-sm">
          Tidy up
        </h3>
        <div className="w-32">
          <NativeSelect
            size="sm"
            aria-label="Tidy up by itself"
            value={every}
            disabled={setting.acting}
            onChange={({ target }) =>
              void setting.change('bots.memoryUpkeep', {
                name,
                every: target.value as MemoryEvery,
              })
            }
          >
            {EVERY.map(([value, label]) => (
              <NativeSelectOption key={value} value={value}>
                {label}
              </NativeSelectOption>
            ))}
          </NativeSelect>
        </div>
        <Button
          size="sm"
          variant="outline"
          disabled={tidy.acting || !!bot.paused || memory.lines.length < 2}
          onClick={() => void tidy.change('bots.memoryTidy', { name })}
        >
          {tidy.acting && <Spinner />}
          {tidy.acting ? 'Tidying...' : 'Tidy now'}
        </Button>
      </div>
      <Muted size="xs">
        Merges repeats, drops what a newer line replaced and archives old facts. Each time uses your
        plan and counts as this bot's usage.{bot.paused && ' Paused bots are not tidied.'}
      </Muted>
      {every !== 'off' && (
        <BotScheduler scheduler={scheduler} onInstalled={() => void props.onChanged()} />
      )}
      {last?.outcome === 'failed' && (
        <ErrorLine className="text-xs">
          Could not tidy, {stamp(last.at, now)}: {last.reason}
        </ErrorLine>
      )}
      {words && (
        <div className="flex flex-wrap items-baseline gap-x-2">
          <Muted size="xs">{words}</Muted>
          {last?.outcome === 'tidied' && (
            <Button size="xs" variant="link" className="h-auto px-0" onClick={props.onReview}>
              Review
            </Button>
          )}
        </div>
      )}
    </section>
  );
}
