import { Bot, Eye, LayoutList, PanelBottom, Percent } from 'lucide-react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { BAR_LAYOUTS } from '@/features/usage/statusBar/statusBarFit';
import { ToggleField } from '../controls/ToggleField';
import { SettingRow } from '../SettingRow';
import { SettingSection } from '../SettingSection';
import { useSettings } from '../useSettings';
import { StatusBarAgents } from './StatusBarAgents';
import { StatusBarPreview } from './StatusBarPreview';

/**
 * Settings > General's Status bar (#1315): a live preview of the bar, its switch, Detailed or
 * Compact, % used or % remaining, and a chip per agent to hide it (a hidden Antigravity is not
 * read in the background).
 */
export function StatusBarSettings() {
  const { config, acting, save } = useSettings();
  const { appearance } = config;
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
        <StatusBarPreview appearance={appearance} />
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
        description="Detailed: every window with its bar. Compact: the 5-hour window per agent, or Weekly once it is used up"
        control={
          <SegmentedControl
            label="Layout"
            value={appearance.statusBarLayout}
            disabled={acting}
            options={BAR_LAYOUTS}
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
          <StatusBarAgents
            hidden={appearance.statusBarHidden}
            disabled={acting}
            onHidden={(hidden) => save('appearance.statusBarHidden', hidden)}
          />
        }
      />
    </SettingSection>
  );
}
