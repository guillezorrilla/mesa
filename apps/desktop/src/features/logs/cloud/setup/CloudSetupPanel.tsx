import { useState } from 'react';
import { NumberedStep } from '@/components/steps/NumberedStep';
import { Muted } from '@/components/text/Muted';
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
  return (
    <section aria-label="Set up Cloud Logs" className="mx-auto grid w-full max-w-3xl gap-8 py-6">
      <header className="grid gap-1">
        <h2 className="text-lg font-semibold tracking-tight">Read your Google Cloud logs</h2>
        <Muted>
          Mesa reads the projects with your own gcloud sign-in, so it keeps no Google token.
        </Muted>
      </header>
      <ol className="grid gap-8">
        <NumberedStep
          n={1}
          title="Projects"
          line="The GCP projects your services log to, read together."
        >
          <CloudProjectPicker
            projects={found.data?.projects}
            groups={found.data?.groups}
            current={current}
            picked={picked}
            onPicked={setPicked}
            error={found.error && !found.busy ? { message: found.error.message, fix } : undefined}
            onRetry={() => void found.refresh()}
          />
        </NumberedStep>
        <NumberedStep
          n={2}
          title="Envs"
          line="Optional. Each env is a Logging filter applied in every project; rows of one name join."
        >
          <CloudEnvPicker
            rows={rows}
            busy={suggested.busy}
            error={suggested.error && !suggested.busy ? suggested.error.message : undefined}
            onRetry={() => void suggested.refresh()}
            onRows={setRows}
          />
        </NumberedStep>
        <NumberedStep
          n={3}
          title="Saved views"
          line="Filters you open in Explore; a log-based metric's view also counts over days."
        >
          <Label className="gap-2 text-sm font-normal">
            <Checkbox checked={importing} onCheckedChange={(on) => setImporting(on === true)} />
            Turn each project's log-based metrics into saved views
          </Label>
        </NumberedStep>
      </ol>
      <footer className="flex items-center gap-2 border-t pt-5">
        <Button disabled={!picked.length || saving} onClick={() => void save()}>
          {saving
            ? 'Saving'
            : `Save ${plural(picked.length, 'project')}${envCount ? ` and ${plural(envCount, 'env')}` : ''}`}
        </Button>
      </footer>
    </section>
  );
}
