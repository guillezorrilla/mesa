import type { AgentLimits } from '@mesa/core';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { Button } from '@/components/ui/button';
import { useNow } from '@/lib/time/useNow';
import { NO_AGENTS, readAges } from '../limits/limitText';
import type { PercentShown } from '../limits/percentShown';
import { RefreshLimitsButton } from '../limits/RefreshLimitsButton';
import { RosterRow } from './RosterRow';
import { BAR_LAYOUTS, type BarLayout } from './statusBarFit';

const PERCENTS = [
  ['used', '% used'],
  ['remaining', '% left'],
] as const;

/**
 * The Usage popover (#1315, orca's roster): every installed agent as a row, tightest first (as
 * `mesa usage limits` sorts them; RosterRow); Detailed or Compact and % used or % left in plain
 * sight; Refresh all (one refresh reads every agent), and Open Usage.
 */
export function LimitRoster(props: {
  agents: readonly AgentLimits[];
  layout: BarLayout;
  shown: PercentShown;
  onLayout: (layout: BarLayout) => void;
  onShown: (shown: PercentShown) => void;
  refreshing: boolean;
  onRefresh: () => void;
  onUsage: () => void;
  /** The limits changed (a reset spent): read them again. */
  onChanged: () => void;
}) {
  const now = useNow();
  const ages = readAges(props.agents, now);
  return (
    <div data-testid="limit-roster" className="text-sm">
      <div className="flex items-center justify-between gap-2 px-4 pt-3">
        <h2 className="font-semibold">Plan limits</h2>
        <RefreshLimitsButton
          label="Refresh all"
          refreshing={props.refreshing}
          onRefresh={props.onRefresh}
        />
      </div>
      <div className="flex gap-2 border-b px-4 pt-2 pb-3">
        <SegmentedControl
          label="Layout"
          value={props.layout}
          options={BAR_LAYOUTS}
          onChange={props.onLayout}
        />
        <SegmentedControl
          label="Percent"
          value={props.shown}
          options={PERCENTS}
          onChange={props.onShown}
        />
      </div>
      <ul className="max-h-[60vh] divide-y overflow-y-auto">
        {props.agents.map((agent) => (
          <RosterRow
            key={agent.agent}
            agent={agent}
            layout={props.layout}
            shown={props.shown}
            now={now}
            onChanged={props.onChanged}
          />
        ))}
        {!props.agents.length && (
          <li className="px-4 py-6 text-center text-muted-foreground">{NO_AGENTS}</li>
        )}
      </ul>
      <div className="flex items-center justify-between gap-2 border-t px-4 py-2 text-xs text-muted-foreground">
        <span>Tightest first{ages && ` · ${ages}`}</span>
        <Button size="sm" variant="outline" className="h-7 text-xs" onClick={props.onUsage}>
          Open Usage
        </Button>
      </div>
    </div>
  );
}
