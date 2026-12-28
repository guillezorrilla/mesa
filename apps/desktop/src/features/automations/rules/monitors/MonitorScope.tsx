import {
  MONITOR_CHANNEL,
  MONITOR_SERVER,
  type MonitorSource,
  validStatusScope,
} from '@mesa/core/browser';
import { ChevronRight, X } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect } from '@/components/ui/native-select';
import { Textarea } from '@/components/ui/textarea';
import { SourcePickerField } from './SourcePickerField';
import { sourceHint, statusScopes, targetHint } from './sources';
import type { useMonitor } from './useMonitor';

type Connections = ReturnType<typeof useMonitor>['servers']['data'];

export function MonitorScope(props: {
  rows: MonitorSource[];
  onChange: (sources: MonitorSource[]) => void;
  watch: string;
  onWatch: (text: string) => void;
  servers?: Connections;
  optional?: boolean;
  allowStatus?: boolean;
}) {
  const { rows, onChange, watch, optional } = props;
  const relay = !optional && !rows.some((row) => row.check);
  const configured = new Map(
    props.servers?.filter((row) => MONITOR_SERVER.test(row.name)).map((row) => [row.name, row]),
  );
  return (
    <section className="@container min-w-0 space-y-3" aria-label="Monitor sources">
      <div className="flex items-center justify-between gap-2">
        <h3 className="font-semibold text-sm">Sources</h3>
        <div>
          <SourcePickerField
            id="monitor-add"
            relay={relay}
            onPick={(source) => onChange([...rows, { source }])}
          />
        </div>
      </div>
      <ul className="divide-y rounded-md border bg-panel/50">
        {rows.map((row, index) => {
          const { source, channel, server, scope } = row;
          const id = (key: string) => `monitor-${key}${index ? `-${index}` : ''}`;
          const change = (next: MonitorSource) =>
            onChange(rows.map((current, i) => (i === index ? next : current)));
          const invalid = !!channel && !MONITOR_CHANNEL.test(channel);
          const badScope = !!row.check && !!scope && !validStatusScope(row);
          const slack = source === 'Slack';
          const channelField = (
            <Input
              id={id('channel')}
              aria-label={`Slack channel for ${source}`}
              aria-invalid={invalid}
              placeholder="#alerts"
              className="h-8 min-w-0"
              value={channel ?? ''}
              onChange={(e) => {
                const next = e.target.value.trim() || undefined;
                change({
                  ...row,
                  channel: next,
                  check: next ? undefined : row.check,
                  server: !slack && !!next !== !!channel ? undefined : server,
                });
              }}
            />
          );
          const scopeField = (
            <Input
              id={id('scope')}
              className="h-8 min-w-0"
              aria-label={`Scope for ${source}`}
              aria-invalid={badScope}
              placeholder={targetHint(source)}
              maxLength={500}
              value={scope ?? ''}
              onChange={(e) =>
                change({ ...row, scope: e.target.value.trim() ? e.target.value : undefined })
              }
            />
          );
          return (
            <li key={id(source)} className="space-y-1.5 p-2.5">
              <div className="flex items-start gap-2">
                <div className="grid min-w-0 flex-1 gap-2 @sm:grid-cols-[minmax(0,2fr)_minmax(0,3fr)]">
                  <SourcePickerField
                    id={id('source')}
                    source={source}
                    relay={relay}
                    onPick={(next) => {
                      if (next !== source) change({ source: next });
                    }}
                  />
                  {slack ? channelField : scopeField}
                </div>
                {rows.length > 1 && (
                  <IconButton
                    label={`Remove ${source} source`}
                    icon={X}
                    onClick={() => onChange(rows.filter((_, i) => i !== index))}
                  />
                )}
              </div>
              {props.allowStatus && !channel && Object.hasOwn(statusScopes, source) && (
                <div className="space-y-1">
                  <NativeSelect
                    aria-label={`Check method for ${source}`}
                    id={id('method')}
                    value={row.check ?? 'agent'}
                    onChange={(e) =>
                      change({ ...row, check: e.target.value === 'status' ? 'status' : undefined })
                    }
                  >
                    <option value="agent">Agent every check</option>
                    <option value="status">Read status first</option>
                  </NativeSelect>
                  {row.check && (
                    <Muted size="xs">
                      {statusScopes[source]}. Requires a scoped credential in the profile secret
                      store. Mesa reads automatically. Instructions apply only on changes or
                      recovery unless another source needs the agent.
                    </Muted>
                  )}
                </div>
              )}
              {badScope && <ErrorLine>Use the scope format shown for {source}.</ErrorLine>}
              {invalid && <ErrorLine>Use a Slack channel name or ID, such as #alerts.</ErrorLine>}
              <details className="group">
                <summary className="flex w-fit cursor-pointer items-center gap-1 rounded text-muted-foreground text-xs hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring">
                  <ChevronRight aria-hidden className="size-3.5 group-open:rotate-90" />
                  {channel && !slack
                    ? `Through Slack ${channel}`
                    : (server ?? 'Connection and setup')}
                </summary>
                <div className="mt-2 grid gap-2 pl-4">
                  <Muted size="xs">{sourceHint(channel ? 'Slack' : source)}</Muted>
                  {slack ? (
                    scopeField
                  ) : (
                    <div className="grid gap-1">
                      <Label htmlFor={id('channel')} className="text-xs">
                        Read through Slack instead (optional)
                      </Label>
                      {channelField}
                    </div>
                  )}
                  {(configured.size > 0 || server) && (
                    <div className="grid gap-1">
                      <Label htmlFor={id('server')} className="text-xs">
                        Agent connection
                      </Label>
                      <NativeSelect
                        id={id('server')}
                        value={server ?? ''}
                        onChange={(e) => change({ ...row, server: e.target.value || undefined })}
                      >
                        <option value="">Automatic</option>
                        {server && !configured.has(server) && (
                          <option value={server}>{server} (saved)</option>
                        )}
                        {[...configured.values()].map((item) => (
                          <option key={item.name} value={item.name} disabled={item.disabled}>
                            {item.name} (
                            {item.status ?? (item.disabled ? 'Disabled' : 'Configured')})
                          </option>
                        ))}
                      </NativeSelect>
                    </div>
                  )}
                </div>
              </details>
            </li>
          );
        })}
      </ul>
      <div className="space-y-1">
        <Label htmlFor="monitor-watch">What to watch{optional && ' (optional)'}</Label>
        <Textarea
          id="monitor-watch"
          rows={1}
          className="min-h-9"
          maxLength={optional ? 500 : 20000}
          value={watch}
          placeholder={
            rows.length > 1
              ? 'Match related alerts across these sources.'
              : 'Specify which changes or failures to investigate.'
          }
          onChange={(e) => props.onWatch(e.target.value)}
        />
      </div>
    </section>
  );
}
