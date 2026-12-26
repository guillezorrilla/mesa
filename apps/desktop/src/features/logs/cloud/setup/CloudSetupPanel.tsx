import { Loader2 } from 'lucide-react';
import { useState } from 'react';
import { PageHeader } from '@/components/layout/PageHeader';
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
 * projects and the Logs menu's Edit envs the envs.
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
  const fix = (found.error?.details as { fix?: string } | undefined)?.fix;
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
        description="Mesa reads the projects with your own gcloud sign-in, so it keeps no Google token."
      />
      <StepStack
        at={at}
        onOpen={setAt}
        parts={[
          {
            id: 'projects',
            title: 'Projects',
            line: 'The GCP projects your services log to, read together.',
            done: some,
            opens: true,
            body: (
              <CloudProjectPicker
                projects={found.data?.projects}
                groups={found.data?.groups}
                current={current}
                picked={picked}
                onPicked={setPicked}
                error={
                  found.error && !found.busy ? { message: found.error.message, fix } : undefined
                }
                onRetry={() => void found.refresh()}
              />
            ),
          },
          {
            id: 'envs',
            title: 'Envs (optional)',
            line: 'Each env is a Logging filter applied in every project. Rows of one name join.',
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
            line: "Filters you open in Explore. A log-based metric's view also counts over days.",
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
          {saving && <Loader2 aria-hidden className="animate-spin motion-reduce:animate-none" />}
          {saving
            ? 'Saving...'
            : !some
              ? 'Save'
              : `Save ${plural(picked.length, 'project')}${envCount ? ` and ${plural(envCount, 'env')}` : ''}`}
        </Button>
      </footer>
    </section>
  );
}
