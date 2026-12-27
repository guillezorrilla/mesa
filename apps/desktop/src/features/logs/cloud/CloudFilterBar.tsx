import type { GcpLogs } from '@mesa/core';
import { ALL_ENVS } from '@mesa/core/browser';
import { Bug, Cloud, Search } from 'lucide-react';
import type { ReactNode } from 'react';
import { TabLine } from '@/components/controls/TabLine';
import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { Switch } from '@/components/ui/switch';
import type { CloudFilters } from '@/lib/client/projects/logs';
import type { CloudMode } from '@/lib/window/workspaceView';
import { CloudServiceField } from './CloudServiceField';
import { CLOUD_RANGES, type CloudRange } from './entries/cloudLines';
import { LogAgentMenu } from './LogAgentMenu';
import { CloudProjectSwitcher } from './setup/CloudProjectSwitcher';
import { useLogAgent } from './useLogAgent';

const VIEWS = [
  ['errors', Bug, 'Error Reporting', 'Find recurring and new errors'],
  ['explorer', Search, 'Logs Explorer', 'Search entries or ask a question'],
] as const;

const tabs = VIEWS.map(
  ([mode, Icon, name, description]) =>
    [
      mode,
      <span key={mode} className="flex items-center gap-2 text-left whitespace-normal">
        <Icon aria-hidden className="size-4 shrink-0" />
        <span>
          {name}
          <span className="block text-xs font-normal text-muted-foreground">{description}</span>
        </span>
      </span>,
    ] as const,
);

/** Cloud Logs navigation above the scope shared by both views. */
export function CloudFilterBar(props: {
  gcp: GcpLogs;
  mask: boolean;
  mode: CloudMode;
  filters: CloudFilters;
  env: string | undefined;
  onMode: (mode: CloudMode) => void;
  onFilters: (filters: CloudFilters) => void;
  library: ReactNode;
  actions?: ReactNode;
}) {
  const { name } = useLogAgent();
  const { filters } = props;
  const envs = Object.keys(props.gcp.envs);
  const set = (next: Partial<CloudFilters>) => props.onFilters({ ...filters, ...next });
  return (
    <div className="flex flex-wrap items-center gap-2 [&_[data-slot=native-select-wrapper]]:w-auto">
      <div className="flex w-full flex-wrap items-center justify-between gap-x-4 gap-y-2 border-b">
        <TabLine
          className="gap-1 [&>button]:px-3 [&>button]:py-2"
          label="Cloud log views"
          tabs={tabs}
          value={props.mode}
          onChange={props.onMode}
        />
        <div className="flex items-center gap-3">
          <span className="inline-flex items-center gap-1.5 text-xs text-muted-foreground">
            <Cloud aria-hidden className="size-4" /> Google Cloud
          </span>
          {props.library}
          <LogAgentMenu />
        </div>
      </div>
      <CloudProjectSwitcher
        gcp={props.gcp}
        onSwitched={() => set({ services: undefined, projects: undefined })}
      />
      {envs.length > 0 && (
        <NativeSelect
          aria-label="Environment"
          size="sm"
          className="text-xs"
          value={props.env}
          onChange={(event) => set({ env: event.currentTarget.value, services: undefined })}
        >
          <NativeSelectOption value={ALL_ENVS}>All environments</NativeSelectOption>
          {envs.map((name) => (
            <NativeSelectOption key={name} value={name}>
              {name}
            </NativeSelectOption>
          ))}
        </NativeSelect>
      )}
      <CloudServiceField
        env={filters.env}
        picked={filters.services ?? []}
        onChange={(picked) => set({ services: picked.length ? picked : undefined })}
      />
      <NativeSelect
        aria-label="Time range"
        size="sm"
        className="text-xs"
        value={filters.since ?? '1h'}
        onChange={(event) => set({ since: event.currentTarget.value })}
      >
        {Object.entries(CLOUD_RANGES).map(([value, [label]]) => (
          <NativeSelectOption key={value} value={value as CloudRange}>
            {label}
          </NativeSelectOption>
        ))}
      </NativeSelect>
      <Label
        className="gap-1.5 text-xs font-normal text-muted-foreground"
        title="Leaves out load balancer, proxy, GKE system and audit logs"
      >
        <Switch
          checked={!filters.all}
          onCheckedChange={(on) => set({ all: on ? undefined : true })}
        />
        Your services only
      </Label>
      {props.env === 'prod' && props.mode === 'explorer' && (
        <span className="inline-flex items-center gap-1.5 rounded-full border px-2 py-0.5 text-[11.5px] text-muted-foreground">
          <span aria-hidden className="size-1.5 rounded-full bg-state-waiting" />
          prod: {name} reads {props.mask ? 'masked' : 'unmasked'} entries
        </span>
      )}
      <div className="ml-auto flex items-center gap-1">{props.actions}</div>
    </div>
  );
}
