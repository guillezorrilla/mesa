import type { ApiCollection, ApiEnvironment } from '@mesa/core/browser';
import { ListChecks, Play, Workflow } from 'lucide-react';
import { useState } from 'react';
import { MenuRow } from '@/components/controls/MenuRow';
import { TabLine } from '@/components/controls/TabLine';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { CenteredState } from '@/components/status/CenteredState';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Button } from '@/components/ui/button';
import { usePlace } from '@/lib/place/usePlace';
import { RunAccessPanel } from './RunAccessPanel';
import { RunDataPanel } from './RunDataPanel';
import { RunLoadPanel } from './RunLoadPanel';
import { RunReportPanel } from './RunReportPanel';
import { RunRequestsPanel } from './RunRequestsPanel';
import { type RunTab, useCollectionRun } from './useCollectionRun';

const unsupported = {
  script: 'Scripts are unsupported',
  package: 'A required package is unavailable',
  completion: 'Unsupported callback or delay over 1 second',
  visualizer: 'Unsupported response template',
};

const tabs: [RunTab, string][] = [
  ['requests', 'Requests'],
  ['data', 'Data'],
  ['access', 'Private values'],
  ['load', 'Load'],
  ['results', 'Results'],
];

type Props = { collection: ApiCollection; environment?: ApiEnvironment };

export function CollectionRunner({
  disabled,
  library,
  ...props
}: Props & { disabled: boolean; library?: boolean }) {
  // A library refresh may replace requests or variables under the same IDs during review.
  const [review, setReview] = useState<Props>();
  const { machine, live } = usePlace();
  if (machine !== undefined || !live) return null;
  const trigger = {
    disabled: disabled || !props.collection.requests.length,
    onClick: () => setReview(props),
  };
  return (
    <>
      {library ? (
        <MenuRow className="gap-2 text-[13px]" {...trigger}>
          <Workflow aria-hidden />
          Collection runner
        </MenuRow>
      ) : (
        <Button size="sm" variant="outline" {...trigger}>
          <Play aria-hidden />
          Run collection
        </Button>
      )}
      {review && <CollectionRunDialog {...review} close={() => setReview(undefined)} />}
    </>
  );
}

function CollectionRunDialog({ collection, environment, close }: Props & { close: () => void }) {
  const s = useCollectionRun(collection, environment);
  const blocked = s.blocked;
  const reason = blocked?.client
    ? `The runner cannot send ${blocked.client.kind} requests`
    : unsupported[blocked?.runnerHooks?.blocked ?? 'script'];
  return (
    <ActionDialog
      // A new frame forgets the typed text it was watching, so Cancel run never asks.
      key={s.running ? 'running' : 'ready'}
      testId="api-run"
      size="large"
      title="Collection runner"
      description={`${collection.name} on This Mac with ${environment?.name ?? 'no environment'}. Sends real requests. JavaScript stays off.`}
      setup
      kept={s.running}
      dirty={!s.running && s.dirty}
      error={
        blocked
          ? `${reason} at ${[collection.name, blocked.folder, blocked.name].filter(Boolean).join('/')}. Untick it to run the others.`
          : s.error
      }
      note={s.tab !== 'requests' && `${s.selected.length} of ${s.scoped.length} selected`}
      cancel={s.running ? 'Cancel run' : s.report ? 'Close' : 'Cancel'}
      onCancel={s.running ? s.cancel : close}
      submit={{
        label:
          s.data.status === 'loading' ? (
            'Reading data...'
          ) : s.running ? (
            s.stopping ? (
              'Cancelling...'
            ) : (
              'Running...'
            )
          ) : (
            <>
              <Play aria-hidden />
              Run selection
            </>
          ),
        testId: 'api-run-submit',
        disabled: !s.canRun,
      }}
      onSubmit={() => s.run()}
    >
      <TabLine
        label="Collection runner"
        look="pill"
        className="overflow-x-auto border-b px-4 py-1 *:focus-visible:ring-inset"
        tabs={tabs.filter(([tab]) => tab !== 'access' || s.access.needed || s.tab === 'access')}
        value={s.tab}
        onChange={s.setTab}
      />
      <div role="tabpanel" aria-label={s.tab} className="grid min-w-0 gap-4 text-sm">
        {s.tab === 'results' ? (
          s.report ? (
            <RunReportPanel
              report={s.report}
              collection={collection}
              rerun={s.canRun ? s.run : undefined}
            />
          ) : (
            <CenteredState
              icon={ListChecks}
              title="No results yet"
              message="Each request and its checks appear here when the run ends."
            />
          )
        ) : (
          <fieldset disabled={s.running} inert={s.running} className="grid min-w-0 gap-4">
            {s.tab === 'data' ? (
              <RunDataPanel data={s.data} />
            ) : s.tab === 'access' ? (
              <RunAccessPanel access={s.access} />
            ) : s.tab === 'load' ? (
              <RunLoadPanel load={s.load} />
            ) : (
              <RunRequestsPanel run={s} />
            )}
          </fieldset>
        )}
        {s.selected.some((r) => !r.settings.verifyTls) && (
          <ErrorLine>At least one selected request has TLS verification off.</ErrorLine>
        )}
      </div>
    </ActionDialog>
  );
}
