import type { BotApp, BotApps } from '@mesa/core';
import { AGENT_LABELS } from '@mesa/core/browser';
import { useOptimistic, useState, useTransition } from 'react';
import { FilterField } from '@/components/controls/FilterField';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Switch } from '@/components/ui/switch';
import { useChange } from '@/lib/calls/useChange';
import { SettingLine } from '../../../edit/SettingLine';
import { appFrom, appGroups, appName, canSwitch } from './appWords';

/** An agent with this many apps or fewer needs no search. */
const FEW = 6;

/** The agent's apps in groups, with a switch for each one, for a group and for all of them. */
export function AppList(props: { name: string; data: BotApps; refresh: () => Promise<void> }) {
  const { name, data } = props;
  const { change } = useChange(props.refresh);
  const [saving, start] = useTransition();
  const [search, setSearch] = useState('');
  const [apps, flip] = useOptimistic(
    data.apps,
    (all, to: { apps: readonly string[]; on: boolean }) =>
      all.map((each) => (to.apps.includes(each.name) ? { ...each, on: to.on } : each)),
  );
  const turn = (to: { apps: readonly string[]; on: boolean }) =>
    start(async () => {
      flip(to);
      await change('bots.app', { name, ...to });
    });
  if (!apps.length)
    return <Muted>{AGENT_LABELS[data.agent]} has no connector or MCP server here.</Muted>;
  const words = search.trim().toLowerCase();
  const found = apps.filter((app) =>
    `${appName(app)}\n${appFrom(app)}\n${app.name}`.toLowerCase().includes(words),
  );
  const shared = { saving, onTurn: turn };
  return (
    <div className="space-y-4">
      <div className="flex items-center justify-between gap-3">
        <p className="text-sm" role="status">
          {apps.filter(({ on }) => on).length} of {apps.length} on
        </p>
        <TurnAll {...shared} of="all apps" apps={apps} />
      </div>
      {apps.length > FEW && (
        <FilterField
          label="Search apps"
          placeholder="Search apps"
          value={search}
          onChange={setSearch}
        />
      )}
      {!found.length && <Muted>No app matches</Muted>}
      {appGroups(found).map(([group, held]) => (
        <FoldGroup
          // Open while it holds what was searched for, though it was folded before.
          key={`${group}${words && ' found'}`}
          name={group}
          count={held.length}
          action={!words && <TurnAll {...shared} of={group} apps={held} />}
        >
          <ul aria-label={group} className="space-y-3 pt-1 pb-2">
            {held.map((app) => (
              <li key={app.name}>
                <SettingLine
                  label={appName(app)}
                  htmlFor={`bot-app-${app.name}`}
                  hint={
                    <span className="break-words">
                      {appFrom(app)}
                      {app.fixed && (
                        <span className="block">Cannot be turned off: {app.fixed}.</span>
                      )}
                    </span>
                  }
                  control={
                    canSwitch(app) && (
                      <Switch
                        id={`bot-app-${app.name}`}
                        checked={app.on}
                        disabled={saving}
                        onCheckedChange={(on) => turn({ apps: [app.name], on })}
                      />
                    )
                  }
                />
              </li>
            ))}
          </ul>
        </FoldGroup>
      ))}
    </div>
  );
}

/** Turns on those of `apps` that are off or, with every one on, all of them off. */
function TurnAll(props: {
  of: string;
  apps: readonly BotApp[];
  saving: boolean;
  onTurn: (to: { apps: readonly string[]; on: boolean }) => void;
}) {
  const on = props.apps.some((app) => !app.on);
  const turned = props.apps.filter((app) => app.on !== on && canSwitch(app));
  if (!turned.length || props.apps.length < 2) return null;
  return (
    <Button
      type="button"
      size="xs"
      variant="ghost"
      className="text-muted-foreground"
      aria-label={`Turn ${on ? 'on' : 'off'} ${props.of}`}
      disabled={props.saving}
      onClick={() => props.onTurn({ apps: turned.map(({ name }) => name), on })}
    >
      Turn all {on ? 'on' : 'off'}
    </Button>
  );
}
