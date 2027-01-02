import type { Bot, BotLook, LookEvery } from '@mesa/core';
import { lookRuns, lookWhen } from '@mesa/core/browser';
import { ScanEye } from 'lucide-react';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Spinner } from '@/components/status/Spinner';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import type { Scheduler } from '@/features/automations/scheduler/useScheduler';
import { useChange } from '@/lib/calls/useChange';
import { SavedInput } from '../settings/SavedInput';
import { useBotLook } from '../useBotLook';
import { WakeRow } from './WakeRow';

const EVERY: readonly [LookEvery, string][] = [
  ['4h', 'Every 4 hours'],
  ['twice', 'Twice a day'],
  ['morning', 'Each morning'],
];

/** When the bot looks around for what waits on the person, and a look now. It only reads. */
export function LookRow({ bot, scheduler }: { bot: Bot; scheduler: Scheduler }) {
  const { data, error, refresh } = useBotLook(bot.name);
  return (
    <FoldGroup name="Looks around">
      <Muted size="xs" className="pb-1">
        Reads your tickets, pull requests and sessions, and suggests next steps on Home. It changes
        nothing. Each look uses your plan and counts as this bot's usage.
      </Muted>
      {error && !data && <ErrorLine className="text-xs">{error.message}</ErrorLine>}
      {data && <Row bot={bot} look={data} scheduler={scheduler} onChanged={refresh} />}
    </FoldGroup>
  );
}

function Row(props: {
  bot: Bot;
  look: BotLook;
  scheduler: Scheduler;
  onChanged: () => Promise<void>;
}) {
  const { bot, look } = props;
  const { name } = bot;
  const setting = useChange(props.onChanged);
  // Apart from the settings: a look takes a minute.
  const looking = useChange(props.onChanged);
  const on = look.every !== 'off';
  const set = (to: { every?: LookEvery; weekdays?: boolean; focus?: string }) =>
    void setting.change('bots.lookSchedule', { name, every: look.every, ...to });
  return (
    <>
      <ul>
        <WakeRow
          icon={ScanEye}
          name="Look around"
          when={on ? lookWhen(look) : undefined}
          scheduler={props.scheduler}
          runs={lookRuns(look)}
          on={on}
          paused={!!bot.paused}
          disabled={setting.acting || (!look.readsOnly && !on)}
          onSwitch={(next) => set({ every: next ? 'morning' : 'off' })}
          control={
            <div className="space-y-2">
              {on && !look.weeklyCost && <p>What it costs a week shows after its first look.</p>}
              {on && (
                <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
                  <NativeSelect
                    size="sm"
                    aria-label="How often it looks"
                    className="h-7 py-0 text-xs"
                    value={look.every}
                    disabled={setting.acting}
                    onChange={({ target }) => set({ every: target.value as LookEvery })}
                  >
                    {EVERY.map(([every, label]) => (
                      <NativeSelectOption key={every} value={every}>
                        {label}
                      </NativeSelectOption>
                    ))}
                  </NativeSelect>
                  {/* biome-ignore lint/a11y/noLabelWithoutControl: the checkbox inside is the control */}
                  <label className="flex items-center gap-2">
                    <Checkbox
                      checked={look.weekdays}
                      disabled={setting.acting}
                      onCheckedChange={(weekdays) => set({ weekdays: weekdays === true })}
                    />
                    Weekdays only
                  </label>
                </div>
              )}
              <SavedInput
                aria-label="What to look for"
                placeholder="What to look for, such as reviews first"
                className="h-8 text-xs"
                maxLength={500}
                saved={look.focus ?? ''}
                onSave={(focus) => set({ focus })}
                onRevert={() => {}}
              />
              <Button
                size="xs"
                variant="outline"
                disabled={looking.acting || !!bot.paused || !look.readsOnly}
                onClick={() => void looking.change('bots.lookNow', { name })}
              >
                {looking.acting && <Spinner />}
                {looking.acting ? 'Looking...' : 'Look now'}
              </Button>
            </div>
          }
        />
      </ul>
      {!look.readsOnly && (
        <Muted size="xs" className="pt-1">
          Mesa cannot hold this bot's agent to reading, so it cannot look around.
        </Muted>
      )}
    </>
  );
}
