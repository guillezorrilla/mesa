import { AGENT_LABELS, AGENT_NAMES } from '@mesa/core/browser';
import { Bot, Check, Eye, LayoutList, PanelBottom, Percent } from 'lucide-react';
import { Muted } from '@/components/Muted';
import { SegmentedControl } from '@/components/SegmentedControl';
import { LimitChips } from '@/features/usage/LimitChips';
import { usePlanLimits } from '@/features/usage/usePlanLimits';
import { cn } from '@/lib/utils';
import { ToggleField } from './controls/ToggleField';
import { SettingRow } from './SettingRow';
import { SettingSection } from './SettingSection';
import { useSettings } from './useSettings';

/**
 * Settings > General's Status bar (#1315): a live preview of the bar, its switch, Detailed or
 * Compact, % used or % remaining, and a chip per agent to hide it (a hidden Antigravity is not
 * read in the background).
 */
export function StatusBarSettings() {
  const { config, acting, save } = useSettings();
  const { appearance } = config;
  const limits = usePlanLimits();
  const hidden = appearance.statusBarHidden;
  const read = limits.agents?.some((agent) => agent.limits?.length);
  return (
    <SettingSection
      id="status-bar"
      title="Status bar"
      description="Plan limit chips under the workspace"
      group="Status bar"
      groupIcon={PanelBottom}
    >
      <SettingRow
        icon={Eye}
        title="Preview"
        description="Updates as you change the rows below"
        keywords="status bar plan limits usage"
      >
        <div
          data-testid="status-bar-preview"
          className="flex h-7 items-center gap-1 overflow-x-auto rounded-md border bg-background px-2"
        >
          {read ? (
            <LimitChips
              agents={limits.agents ?? []}
              appearance={appearance}
              // The chosen layout as drawn on a wide window; the strip scrolls rather than refits.
              width={Number.POSITIVE_INFINITY}
              refreshing={limits.refreshing}
              rosterOpen={false}
              onRoster={() => {}}
              onRefresh={() => void limits.refreshAll()}
              onUsage={() => {}}
            />
          ) : (
            <Muted size="xs">No plan limit readings yet</Muted>
          )}
        </div>
      </SettingRow>
      <SettingRow
        icon={PanelBottom}
        title="Status bar"
        description="Plan limits along the window's bottom edge"
        keywords="usage plan limit gauge"
        htmlFor="appearance-status-bar"
        control={
          <ToggleField
            id="appearance-status-bar"
            path="appearance.statusBar"
            checked={appearance.statusBar}
          />
        }
      />
      <SettingRow
        icon={LayoutList}
        title="Layout"
        description="Detailed: every window with its bar. Compact: the tightest window per agent"
        control={
          <SegmentedControl
            label="Layout"
            value={appearance.statusBarLayout}
            disabled={acting}
            options={[
              ['detailed', 'Detailed'],
              ['compact', 'Compact'],
            ]}
            onChange={(layout) => save('appearance.statusBarLayout', layout)}
          />
        }
      />
      <SettingRow
        icon={Percent}
        title="Show"
        description="What the percent counts"
        control={
          <SegmentedControl
            label="Show"
            value={appearance.statusBarPercent}
            disabled={acting}
            options={[
              ['used', '% used'],
              ['remaining', '% remaining'],
            ]}
            onChange={(shown) => save('appearance.statusBarPercent', shown)}
          />
        }
      />
      <SettingRow
        icon={Bot}
        title="Agents"
        description="Whose chip the bar shows; a hidden Antigravity is not read in the background"
        keywords="claude codex antigravity hide"
        control={
          <span className="flex flex-wrap gap-2">
            {AGENT_NAMES.map((agent) => {
              const shown = !hidden.includes(agent);
              return (
                <button
                  key={agent}
                  type="button"
                  aria-pressed={shown}
                  disabled={acting}
                  onClick={() =>
                    save(
                      'appearance.statusBarHidden',
                      shown ? [...hidden, agent] : hidden.filter((name) => name !== agent),
                    )
                  }
                  className={cn(
                    'flex items-center gap-1 rounded-full border px-3 py-1 text-xs',
                    shown ? 'bg-accent text-foreground' : 'text-muted-foreground',
                  )}
                >
                  {shown && <Check aria-hidden className="size-3" />}
                  {AGENT_LABELS[agent]}
                </button>
              );
            })}
          </span>
        }
      />
    </SettingSection>
  );
}
