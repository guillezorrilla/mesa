import { useState } from 'react';
import { PageHeader } from '@/components/layout/PageHeader';
import { Spinner } from '@/components/status/Spinner';
import { StepStack } from '@/components/steps/StepStack';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Label } from '@/components/ui/label';
import { useAct } from '@/lib/calls/useAct';
import { useOptional } from '@/lib/calls/useCommand';
import { useCloudLogsConfig } from '../useCloudLogsConfig';
import { CloudEnvPicker } from './CloudEnvPicker';
import { CloudProjectPicker } from './CloudProjectPicker';
import { useEnvRows } from './useEnvRows';

const plural = (count: number, word: string) => `${count} ${word}${count === 1 ? '' : 's'}`;

/**
 * Cloud Logs' first run (CONTEXT.md, Cloud Logs): the GCP projects (every one the account sees,
 * loaded once), envs suggested from their GKE clusters and Cloud Run services, and saved views from
 * their log-based metrics; Save writes logs.gcp. Later, the toolbar's project switcher changes the
 * projects and the Logs menu's Edit environments the envs.
 */
export function CloudSetupPanel(props: { onSaved: () => void }) {
  const found = useOptional('logs.gcpProjects', {});
  const [picked, setPicked] = useState<string[]>([]);
  const { rows, setRows, suggested, envs } = useEnvRows(picked);
  const [importing, setImporting] = useState(true);
  const [at, setAt] = useState(0);
  const { acting: saving, act } = useAct();
  const { setup, importMetrics } = useCloudLogsConfig();
  const current = found.data?.current;
  // The first setup starts from gcloud's default project.
  const [lastCurrent, setLastCurrent] = useState<string>();
  if (current && current !== lastCurrent) {
    setLastCurrent(current);
    if (!picked.length) setPicked([current]);
  }
  const envCount = Object.keys(envs).length;
  const save = () =>
    act(async () => {
      const saved = await setup(picked, envs);
      if (saved && importing) await importMetrics(picked);
      if (saved) props.onSaved();
      return undefined;
    });
  // Everything but the projects is optional, so Save is there from the first part on.
  const some = picked.length > 0;
  return (
    <section aria-label="Set up Cloud Logs" className="mx-auto w-full max-w-2xl space-y-4 py-6">
      <PageHeader
        title="Read your Google Cloud logs"
        description="Pick at least one project, then save to see its errors and log entries. Mesa uses your Google Cloud CLI (gcloud) sign-in."
      />
      <StepStack
        at={at}
        onOpen={setAt}
        parts={[
          {
            id: 'projects',
            title: 'Projects',
            line: 'Select the Google Cloud projects where your services write logs.',
            done: some,
            opens: true,
            body: (
              <CloudProjectPicker
                projects={found.data?.projects}
                groups={found.data?.groups}
                current={current}
                picked={picked}
                onPicked={setPicked}
                error={found.busy ? undefined : found.error}
                onRetry={() => void found.refresh()}
              />
            ),
          },
          {
            id: 'envs',
            title: 'Environments (optional)',
            line: 'Group logs by environment, such as staging or production. Filters with the same name match either source.',
            done: some && envCount > 0,
            opens: some,
            body: (
              <CloudEnvPicker
                rows={rows}
                busy={suggested.busy}
                error={suggested.error && !suggested.busy ? suggested.error.message : undefined}
                onRetry={() => void suggested.refresh()}
                onRows={setRows}
              />
            ),
          },
          {
            id: 'views',
            title: 'Saved views (optional)',
            line: 'Reusable searches in Logs Explorer. A log-based metric can show counts over several days.',
            done: some && importing,
            opens: some,
            body: (
              <Label className="gap-2 text-sm font-normal">
                <Checkbox checked={importing} onCheckedChange={(on) => setImporting(on === true)} />
                Turn each project's log-based metrics into saved views
              </Label>
            ),
          },
        ]}
      />
      <footer className="flex justify-end">
        <Button disabled={!some || saving} onClick={() => void save()}>
          {saving && <Spinner />}
          {saving
            ? 'Saving...'
            : !some
              ? 'Save'
              : `Save ${plural(picked.length, 'project')}${envCount ? ` and ${plural(envCount, 'environment')}` : ''}`}
        </Button>
      </footer>
    </section>
  );
}
