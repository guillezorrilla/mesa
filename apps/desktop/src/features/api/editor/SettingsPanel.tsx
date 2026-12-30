import type { ApiSettings } from '@mesa/core/browser';
import { useId, useState } from 'react';
import { Input } from '@/components/ui/input';
import { NativeSelect } from '@/components/ui/native-select';
import { Switch } from '@/components/ui/switch';
import { SettingRow } from '@/features/settings/SettingRow';
import { SettingSection } from '@/features/settings/SettingSection';

function LimitField({
  id,
  value,
  min,
  max,
  onChange,
  disabled,
}: {
  id: string;
  value: number;
  min: number;
  max: number;
  disabled?: boolean;
  onChange: (value: number) => void;
}) {
  const [draft, edit] = useState<{ original: number; text: string }>();
  const valid = (text: string) => /^\d+$/.test(text) && +text >= min && +text <= max;
  const invalid = draft !== undefined && !valid(draft.text);
  return (
    <div className="text-right">
      <Input
        id={id}
        size="sm"
        inputMode="numeric"
        className="w-28 text-right tabular-nums"
        value={draft?.text ?? value}
        aria-invalid={invalid}
        disabled={disabled}
        onChange={(e) => {
          const text = e.target.value;
          const original = draft?.original ?? value;
          edit({ original, text });
          const next = valid(text) ? +text : original;
          if (next !== value) onChange(next);
        }}
        onBlur={() => edit(undefined)}
        onKeyDown={(e) => {
          if (e.key === 'Enter') e.currentTarget.blur();
          if (e.key === 'Escape' && draft) {
            onChange(draft.original);
            e.stopPropagation();
            edit(undefined);
          }
        }}
      />
      {invalid && (
        <div role="alert" className="text-xs text-state-failed">
          Use {min} to {max}
        </div>
      )}
    </div>
  );
}

export function SettingsPanel({
  settings,
  onChange,
}: {
  settings: ApiSettings;
  onChange: (settings: ApiSettings) => void;
}) {
  const id = useId();
  return (
    <SettingSection id={id} title="Connection" description="">
      <SettingRow
        title="HTTP version"
        htmlFor={`${id}version`}
        control={
          <NativeSelect
            id={`${id}version`}
            size="sm"
            className="w-28"
            value={settings.httpVersion}
            onChange={(e) => onChange({ ...settings, httpVersion: e.target.value })}
          >
            <option>Auto</option>
            <option>HTTP/1.1</option>
            <option>HTTP/2</option>
          </NativeSelect>
        }
      />
      <SettingRow
        title="Request timeout (ms)"
        htmlFor={`${id}timeout`}
        control={
          <LimitField
            id={`${id}timeout`}
            min={1}
            max={120000}
            value={settings.timeoutMs}
            onChange={(timeoutMs) => onChange({ ...settings, timeoutMs })}
          />
        }
      />
      <SettingRow
        title="Verify TLS certificates"
        htmlFor={`${id}tls`}
        description={
          !settings.verifyTls && (
            <span className="text-state-failed">The server's identity will not be verified.</span>
          )
        }
        control={
          <Switch
            id={`${id}tls`}
            checked={settings.verifyTls}
            onCheckedChange={(verifyTls) => onChange({ ...settings, verifyTls })}
          />
        }
      />
      <SettingRow
        title="Follow redirects"
        htmlFor={`${id}follow`}
        control={
          <Switch
            id={`${id}follow`}
            checked={settings.followRedirects}
            onCheckedChange={(followRedirects) => onChange({ ...settings, followRedirects })}
          />
        }
      />
      <SettingRow
        title="Maximum redirects"
        htmlFor={`${id}redirects`}
        control={
          <LimitField
            id={`${id}redirects`}
            min={0}
            max={10}
            value={settings.maxRedirects}
            disabled={!settings.followRedirects}
            onChange={(maxRedirects) => onChange({ ...settings, maxRedirects })}
          />
        }
      />
    </SettingSection>
  );
}
