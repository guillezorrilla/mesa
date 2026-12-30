import type { ApiSettings } from '@mesa/core/browser';
import { useId } from 'react';
import { SettingRow } from '@/features/settings/SettingRow';
import { LimitField } from './LimitField';

export function TimeoutRow({
  settings,
  onChange,
  description,
}: {
  settings: ApiSettings;
  onChange: (settings: ApiSettings) => void;
  description?: string;
}) {
  const id = `${useId()}timeout`;
  return (
    <SettingRow
      title="Request timeout (ms)"
      htmlFor={id}
      description={description}
      control={
        <LimitField
          id={id}
          min={1}
          max={120000}
          value={settings.timeoutMs}
          onChange={(timeoutMs) => onChange({ ...settings, timeoutMs })}
        />
      }
    />
  );
}
