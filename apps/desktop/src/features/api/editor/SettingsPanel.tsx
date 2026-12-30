import type { ApiSettings } from '@mesa/core/browser';
import { RotateCcw } from 'lucide-react';
import { useId, useState } from 'react';
import { FilterField } from '@/components/controls/FilterField';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { Button } from '@/components/ui/button';
import { NativeSelect } from '@/components/ui/native-select';
import { Switch } from '@/components/ui/switch';
import { SettingRow } from '@/features/settings/SettingRow';
import { SettingSection } from '@/features/settings/SettingSection';
import { SettingsQuery } from '@/features/settings/useMatches';
import { LimitField } from './LimitField';
import { initialSettings } from './settings';

export function SettingsPanel({
  settings: local,
  onChange: change,
  defaults = initialSettings,
  setDefaults,
}: {
  settings: ApiSettings;
  onChange: (settings: ApiSettings) => void;
  defaults?: ApiSettings;
  setDefaults?: (settings: ApiSettings) => void;
}) {
  const [scope, setScope] = useState('request');
  const workspace = scope === 'workspace' && !!setDefaults;
  const settings = workspace ? defaults : local;
  const onChange = workspace ? setDefaults : change;
  const id = useId();
  const [query, filter] = useState('');
  function toggle(
    key:
      | 'verifyTls'
      | 'followRedirects'
      | 'keepMethod'
      | 'stripReferer'
      | 'noCache'
      | 'compression'
      | 'proxy'
      | 'privateCa'
      | 'clientCert'
      | 'cookies',
    title: string,
    description: string,
    disabled = false,
  ) {
    return (
      <SettingRow
        title={title}
        htmlFor={id + key}
        description={description}
        control={
          <Switch
            id={id + key}
            checked={!!settings[key]}
            disabled={disabled}
            onCheckedChange={(value) => onChange({ ...settings, [key]: value })}
          />
        }
      />
    );
  }
  return (
    <SettingsQuery value={query}>
      <div key={scope} className="space-y-4">
        <div className="flex items-center justify-between gap-3">
          <SegmentedControl
            label="Settings scope"
            options={[
              ['request', 'This request'],
              ['workspace', 'Workspace defaults'],
            ]}
            value={scope}
            onChange={setScope}
            disabled={!setDefaults}
          />
          <FilterField
            className="ml-auto h-8 max-w-48"
            label="Filter settings"
            value={query}
            onChange={filter}
            placeholder="Find a setting"
          />
          <Button
            size="sm"
            variant="ghost"
            onClick={() => onChange(workspace ? initialSettings : defaults)}
          >
            <RotateCcw />
            Reset
          </Button>
        </div>
        {workspace && (
          <p className="text-xs text-muted-foreground">
            Applies to new requests and existing settings that match the previous defaults.
          </p>
        )}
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
            title="Connection timeout (ms)"
            htmlFor={`${id}connect`}
            description="The request timeout covers all hops."
            control={
              <LimitField
                id={`${id}connect`}
                min={1}
                max={120000}
                value={settings.connectMs ?? settings.timeoutMs}
                onChange={(connectMs) => onChange({ ...settings, connectMs })}
              />
            }
          />
          {toggle(
            'proxy',
            'HTTP proxy',
            'Enter the proxy origin for this HTTPS send. Off connects directly.',
          )}
          {toggle(
            'verifyTls',
            'Verify TLS certificates',
            settings.verifyTls
              ? 'Check the certificate and server identity.'
              : 'Warning. The server identity will not be verified.',
          )}
        </SettingSection>
        <SettingSection
          id={`${id}redirects`}
          title="Redirects"
          description="Different origins are always blocked."
        >
          {toggle(
            'followRedirects',
            'Follow redirects',
            'Only within the same scheme, host and port.',
          )}
          {toggle(
            'keepMethod',
            'Keep original HTTP method',
            'Preserve the method and body even on 301, 302 and 303.',
            !settings.followRedirects,
          )}
          {toggle(
            'stripReferer',
            'Remove Referer on redirect',
            'Omit any Referer header after the first request.',
            !settings.followRedirects,
          )}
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
        <SettingSection id={`${id}data`} title="Request data" description="">
          {toggle(
            'cookies',
            'Manage cookies on send',
            'Add cookies for one origin and path. Response cookies are never replayed.',
          )}
          {toggle(
            'compression',
            'Accept compressed responses',
            'Ask curl to decompress supported formats.',
          )}
          {toggle(
            'noCache',
            'Revalidate cached responses',
            'Send Cache-Control: no-cache unless already set.',
          )}
        </SettingSection>
        <details open={query ? true : undefined}>
          <summary className="cursor-pointer py-2 focus-visible:ring-2">Advanced TLS</summary>
          <SettingSection
            id={`${id}tls`}
            title="Certificates"
            description="Certificate paths are supplied only for this send."
          >
            <SettingRow
              title="TLS version"
              htmlFor={`${id}version-tls`}
              control={
                <NativeSelect
                  size="sm"
                  id={`${id}version-tls`}
                  value={settings.tls ?? ''}
                  onChange={(e) => onChange({ ...settings, tls: e.target.value || undefined })}
                >
                  <option value="">Default</option>
                  <option value="1.2">TLS 1.2</option>
                  <option value="1.3">TLS 1.3</option>
                </NativeSelect>
              }
            />
            {toggle('privateCa', 'Private CA', 'Verify against a local CA bundle.')}
            {toggle(
              'clientCert',
              'Client certificate',
              'Use a local certificate with its key for verified HTTPS.',
            )}
          </SettingSection>
        </details>
      </div>
    </SettingsQuery>
  );
}
