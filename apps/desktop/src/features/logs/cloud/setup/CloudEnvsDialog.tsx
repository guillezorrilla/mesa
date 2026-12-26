import type { GcpLogs } from '@mesa/core';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { useCloudLogsConfig } from '../useCloudLogsConfig';
import { CloudEnvPicker } from './CloudEnvPicker';
import { useEnvRows } from './useEnvRows';

/**
 * The Logs menu's Edit environments (CONTEXT.md, Cloud Logs): the kept envs and the suggestions for the
 * projects read (useEnvRows); Save writes the envs and keeps the projects.
 */
export function CloudEnvsDialog(props: {
  gcp: GcpLogs;
  onSaved: () => void;
  onCancel: () => void;
}) {
  const { rows, setRows, suggested, envs } = useEnvRows(props.gcp.projects, props.gcp.envs);
  const { setup } = useCloudLogsConfig();
  const count = Object.keys(envs).length;
  return (
    <ActionDialog
      testId="cloud-envs-dialog"
      title="Environments"
      description="Each environment filters logs in all selected projects. Filters with the same name match either source."
      size="medium"
      submit={{
        label: `Save ${count} ${count === 1 ? 'environment' : 'environments'}`,
        testId: 'save-cloud-envs',
        disabled: false,
      }}
      onSubmit={async () => {
        if (await setup(props.gcp.projects, envs)) props.onSaved();
      }}
      onCancel={props.onCancel}
    >
      <CloudEnvPicker
        rows={rows}
        busy={suggested.busy}
        error={suggested.error && !suggested.busy ? suggested.error.message : undefined}
        onRetry={() => void suggested.refresh()}
        onRows={setRows}
      />
    </ActionDialog>
  );
}
