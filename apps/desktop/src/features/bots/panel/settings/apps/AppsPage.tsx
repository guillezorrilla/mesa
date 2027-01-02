import type { Bot } from '@mesa/core';
import { AGENT_LABELS } from '@mesa/core/browser';
import { RetryAlert } from '@/components/status/RetryAlert';
import { Muted } from '@/components/text/Muted';
import { useCommand } from '@/lib/calls/useCommand';
import { botLabel } from '../../../botName';
import { Waits } from '../../../edit/SettingLine';
import { useAgentBots } from '../../../useAgentBots';
import { AppList } from './AppList';

/** The apps the bot's agent has, each with a switch that keeps it from the bot and its workers. */
export function AppsPage({ bot, onChanged }: { bot: Bot; onChanged: () => Promise<void> }) {
  const { data, error, refresh } = useCommand('bots.apps', { name: bot.name });
  const label = botLabel(bot.name);
  const chatOnly = useAgentBots(bot.agent)?.appsOff.chatOnly;
  return (
    <div className="space-y-5 px-4 pt-1">
      {error && !data && (
        <RetryAlert title="Could not read its apps" message={error.message} onRetry={refresh} />
      )}
      {!data && !error && <Muted>Reading its apps...</Muted>}
      {data && (
        <>
          <Muted>
            {`The apps ${AGENT_LABELS[data.agent]} has here. ${label} and its workers start without one that is off.`}
          </Muted>
          {data.problem && (
            <RetryAlert title="Some apps may be missing" message={data.problem} onRetry={refresh} />
          )}
          <AppList
            name={bot.name}
            data={data}
            refresh={async () => {
              await Promise.all([refresh(), onChanged()]);
            }}
          />
          {data.waiting.length > 0 && (
            <Waits>
              {data.waiting.length === 1
                ? '1 running session keeps what it started with until it stops'
                : `${data.waiting.length} running sessions keep what they started with until they stop`}
            </Waits>
          )}
          <Muted size="xs">
            A worker in another project also gets that project's own servers.
            {` A command ${label} runs itself is not covered by these switches.`}
            {chatOnly && ` With one off, its sessions always open as a Chat.`}
          </Muted>
        </>
      )}
    </div>
  );
}
