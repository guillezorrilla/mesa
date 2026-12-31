import type { ApiSettings } from '@mesa/core/browser';
import { useId } from 'react';
import { Switch } from '@/components/ui/switch';
import { SettingRow } from '@/features/settings/SettingRow';
import { SettingSection } from '@/features/settings/SettingSection';
import { TimeoutRow } from '../editor/TimeoutRow';

/** The few connection settings a protocol client uses. */
export function ProtocolSettings({
  settings,
  program,
  streaming,
  onChange,
}: {
  settings: ApiSettings;
  /** It runs a program here, so there is no server to verify. */
  program: boolean;
  streaming: boolean;
  onChange: (settings: ApiSettings) => void;
}) {
  const id = useId();
  return (
    <SettingSection
      id="protocol"
      title="Connection"
      description=""
      note="Redirects, proxies, client certificates and cookies apply to HTTP requests only."
    >
      {!program && (
        <SettingRow
          title="Private CA"
          htmlFor={`${id}ca`}
          description="Ask for a local CA file at each send, to verify a TLS server."
          control={
            <Switch
              id={`${id}ca`}
              checked={!!settings.privateCa}
              onCheckedChange={(privateCa) => onChange({ ...settings, privateCa })}
            />
          }
        />
      )}
      <TimeoutRow
        settings={settings}
        description={
          streaming
            ? 'Covers connecting and the whole session. Mesa disconnects when it runs out.'
            : 'Covers connecting and the whole reply.'
        }
        onChange={onChange}
      />
    </SettingSection>
  );
}
