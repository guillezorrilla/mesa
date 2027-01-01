import type { Bot, BotApp, BotApps } from '@mesa/core';
import { AGENT_LABELS } from '@mesa/core/browser';
import { useOptimistic, useTransition } from 'react';
import { Notice } from '@/components/status/Notice';
import { RetryAlert } from '@/components/status/RetryAlert';
import { Muted } from '@/components/text/Muted';
import { Switch } from '@/components/ui/switch';
import { useChange } from '@/lib/calls/useChange';
import { useCommand } from '@/lib/calls/useCommand';
import { botLabel } from '../../botName';
import { SettingLine, Waits } from '../../edit/SettingLine';

const FROM: Record<BotApp['servers'][number]['from'], string> = {
  connector: 'Connector',
  user: 'Your MCP server',
  local: 'Your MCP server in this project',
  project: "The project's MCP server",
  plugin: 'From a plugin',
};

/** The apps the bot's agent has, each with a switch that keeps it from the bot and its workers. */
export function AppsPage({ bot, onChanged }: { bot: Bot; onChanged: () => Promise<void> }) {
  const { data, error, refresh } = useCommand('bots.apps', { name: bot.name });
  const label = botLabel(bot.name);
  return (
    <div className="space-y-5 px-4 pt-1">
      {error && !data && (
        <RetryAlert title="Could not read its apps" message={error.message} onRetry={refresh} />
      )}
      {!data && !error && <Muted>Reading its apps...</Muted>}
      {data && (
        <>
          <Muted>
            {data.noSwitch
              ? `The apps ${AGENT_LABELS[data.agent]} has here. ${label} and its workers can use them all.`
              : `The apps ${AGENT_LABELS[data.agent]} has here. ${label} and its workers start without one that is off.`}
          </Muted>
          {data.noSwitch && (
            <Notice tone="warning" title="These cannot be turned off for a bot">
              <p>{data.noSwitch}.</p>
            </Notice>
          )}
          {data.problem && (
            <RetryAlert title="Some apps may be missing" message={data.problem} onRetry={refresh} />
          )}
          <Apps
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
            {!data.noSwitch && ` A command ${label} runs itself is not covered by these switches.`}
          </Muted>
        </>
      )}
    </div>
  );
}

function Apps(props: { name: string; data: BotApps; refresh: () => Promise<void> }) {
  const { name, data } = props;
  const { change } = useChange(props.refresh);
  const [saving, start] = useTransition();
  const [apps, flip] = useOptimistic(data.apps, (all, app: string) =>
    all.map((each) => (each.name === app ? { ...each, on: !each.on } : each)),
  );
  if (!apps.length)
    return <Muted>{AGENT_LABELS[data.agent]} has no connector or MCP server here.</Muted>;
  return (
    <ul aria-label="Apps" className="space-y-4">
      {apps.map((app) => (
        <li key={app.name}>
          <SettingLine
            label={app.name}
            htmlFor={`bot-app-${app.name}`}
            hint={<Where app={app} />}
            control={
              !data.noSwitch && (
                <Switch
                  id={`bot-app-${app.name}`}
                  checked={app.on}
                  disabled={saving}
                  onCheckedChange={(on) =>
                    start(async () => {
                      flip(app.name);
                      await change('bots.app', { name, app: app.name, on });
                    })
                  }
                />
              )
            }
          />
        </li>
      ))}
    </ul>
  );
}

/** Where the agent has the app from, and whether it is signed in when that is known. */
function Where({ app }: { app: BotApp }) {
  const from = app.servers[0]?.from;
  return (
    <>
      {from ? FROM[from] : 'Not set up now'}
      {app.signedIn === true && ', signed in'}
      {app.signedIn === false && (
        <>
          , <span className="text-state-waiting">needs sign-in</span>
        </>
      )}
    </>
  );
}
