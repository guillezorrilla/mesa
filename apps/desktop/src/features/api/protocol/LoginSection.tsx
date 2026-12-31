import type { ApiRequest } from '@mesa/core/browser';
import { useId } from 'react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { SettingRow } from '@/features/settings/SettingRow';
import { SettingSection } from '@/features/settings/SettingSection';

/** Sign-in for a broker or a database, which take no header. */
export function LoginSection({
  auth,
  onChange,
}: {
  auth: ApiRequest['auth'];
  onChange: (auth: ApiRequest['auth']) => void;
}) {
  return (
    <SettingSection
      id={useId()}
      title="Authorization"
      description="Credentials are entered when you send and discarded afterwards."
    >
      <SettingRow title="Type">
        <SegmentedControl
          label="Sign-in type"
          options={[
            ['none', 'No auth'],
            ['basic', 'Username and password'],
          ]}
          value={auth === 'basic' ? 'basic' : 'none'}
          onChange={(value) => onChange(value === 'basic' ? 'basic' : undefined)}
        />
      </SettingRow>
    </SettingSection>
  );
}
