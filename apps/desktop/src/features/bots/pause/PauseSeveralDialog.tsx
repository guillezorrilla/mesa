import type { Bot } from '@mesa/core';
import { useState } from 'react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { BotTick } from '../BotTick';
import type { Bots } from '../useBots';
import { eachSaid } from './usePauses';

type To = 'pause' | 'resume';
const DONE: Record<To, string> = { pause: 'Paused', resume: 'Resumed' };

/** Pauses or resumes the ticked bots at once, and says of each how it went. */
export function PauseSeveralDialog({ bots }: { bots: Bots }) {
  const run = useRun();
  const { act, acting } = useAct();
  const all = bots.bots ?? [];
  const [to, setTo] = useState<To>(all.some((bot) => !bot.paused) ? 'pause' : 'resume');
  const [picked, setPicked] = useState<readonly string[]>([]);
  const [results, setResults] = useState<Record<string, string>>({});
  const fits = (bot: Bot) => Boolean(bot.paused) === (to === 'resume');
  const names = all.filter((bot) => fits(bot) && picked.includes(bot.name)).map(({ name }) => name);
  return (
    <ActionDialog
      testId="pause-several-dialog"
      title="Pause or resume several"
      description="A paused bot starts nothing new. Its running workers carry on."
      submit={{
        label: `${to === 'pause' ? 'Pause' : 'Resume'} ${names.length || ''}`.trim(),
        testId: 'pause-several',
        disabled: acting || !names.length,
      }}
      onCancel={() => bots.closeDialog()}
      onSubmit={() =>
        void act(async () => {
          const reply = await run(`bots.${to}`, { names });
          if (!reply) return undefined;
          setResults(
            Object.fromEntries(reply.items.map((each) => [each.name, eachSaid(each, DONE[to])])),
          );
          setPicked([]);
          await bots.refresh();
          return undefined;
        })
      }
    >
      <SegmentedControl<To>
        label="What to do"
        className="w-fit"
        options={[
          ['pause', 'Pause'],
          ['resume', 'Resume'],
        ]}
        value={to}
        onChange={setTo}
      />
      <ul aria-label="Bots" className="space-y-1">
        {all.map((bot) => (
          <li key={bot.id}>
            <BotTick
              bot={bot}
              disabled={acting || !fits(bot)}
              checked={fits(bot) && picked.includes(bot.name)}
              onCheckedChange={(on) =>
                setPicked(on ? [...picked, bot.name] : picked.filter((each) => each !== bot.name))
              }
            >
              <span role="status" className="text-muted-foreground text-xs">
                {results[bot.name] ?? (bot.paused ? 'Is paused' : '')}
              </span>
            </BotTick>
          </li>
        ))}
      </ul>
    </ActionDialog>
  );
}
