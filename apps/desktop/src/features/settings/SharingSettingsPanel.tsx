import { Share2 } from 'lucide-react';
import { useState } from 'react';
import { ToggleField } from './controls/ToggleField';
import { SettingRow } from './SettingRow';
import { SettingSection } from './SettingSection';
import { CompanyStore } from './sharing/CompanyStore';
import { SharesTable } from './sharing/SharesTable';
import { StoreChoice } from './sharing/StoreChoice';
import { BucketSetup } from './sharing/setup/BucketSetup';
import type { Start } from './sharing/setup/useBucketSetup';
import { useSettings } from './useSettings';

/** Sharing: whether sessions may be shared, where new shares go, and every share made. */
export function SharingSettingsPanel() {
  const { config, company } = useSettings();
  const off = company?.sets('sharing.enabled') && !config.sharing.enabled;
  const held = company?.sets('sharing.store') || company?.sets('sharing.bucket');
  /** The own bucket's steps, in the place of the page. */
  const [start, setStart] = useState<Start>();
  if (start) return <BucketSetup start={start} onClose={() => setStart(undefined)} />;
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
          description={
            off
              ? 'Nobody can share a session from this Mac. Links you already sent work until you stop them below.'
              : 'Turn it off to block new shares from this profile. Links you already sent work until you stop them below.'
          }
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
        {company && !off && <CompanyStore onSetUp={setStart} />}
      </SettingSection>
      {!off && !held && (
        <SettingSection
          id="store"
          title="Store"
          description="Where new shares are kept. Links you already sent keep working."
        >
          <StoreChoice onSetUp={setStart} />
        </SettingSection>
      )}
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
