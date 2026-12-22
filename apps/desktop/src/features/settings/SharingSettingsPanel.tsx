import { Share2 } from 'lucide-react';
import { ToggleField } from './controls/ToggleField';
import { SettingRow } from './SettingRow';
import { SettingSection } from './SettingSection';
import { SharesTable } from './sharing/SharesTable';
import { StoreChoice } from './sharing/StoreChoice';
import { useSettings } from './useSettings';

/** Sharing: whether sessions may be shared, where new shares go, and every share made. */
export function SharingSettingsPanel() {
  const { config } = useSettings();
  return (
    <>
      <SettingSection
        id="sharing"
        title="Sharing"
        description="Send a read-only copy of a session by link"
      >
        <SettingRow
          icon={Share2}
          title="Allow sharing"
          description="Turn it off to block new shares from this profile. Links you already sent work until you stop them below."
          htmlFor="sharing-enabled"
          keywords="share link session"
          control={
            <ToggleField
              id="sharing-enabled"
              path="sharing.enabled"
              checked={config.sharing.enabled}
            />
          }
        />
      </SettingSection>
      <SettingSection
        id="store"
        title="Store"
        description="Where new shares are kept. Links you already sent keep working."
      >
        <StoreChoice />
      </SettingSection>
      <SettingSection
        id="shares"
        title="Shared sessions"
        description="Everything this profile has shared. Stop sharing deletes the copy, and the link stops working."
      >
        <SharesTable />
      </SettingSection>
    </>
  );
}
