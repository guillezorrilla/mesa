import type { ApiMonitorRun } from '@mesa/core/browser';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { Label } from '@/components/ui/label';
import { NativeSelect } from '@/components/ui/native-select';
import { Textarea } from '@/components/ui/textarea';
import type { AutomationDraft } from './draft';
import { ExampleRows } from './ExampleRows';
import { UnmatchedTraffic } from './UnmatchedTraffic';

export function MockPanel({
  values,
  edit,
  history,
  pending,
}: {
  values: AutomationDraft;
  edit: (value: AutomationDraft) => void;
  history: ApiMonitorRun[];
  pending: boolean;
}) {
  return (
    <>
      <div className="flex flex-wrap items-center justify-between gap-2">
        Mock route
        <SegmentedControl
          label="Mock route"
          value={values.flow.endpoint}
          disabled={pending}
          options={[
            ['/health', '/health'],
            ['/ready', '/ready'],
          ]}
          onChange={(endpoint) => edit({ ...values, flow: { ...values.flow, endpoint } })}
        />
      </div>
      <Label className="grid gap-1">
        Monitor request
        <NativeSelect
          disabled={pending}
          value={values.route}
          onChange={(e) =>
            edit({
              ...values,
              route:
                e.target.value === '/missing'
                  ? '/missing'
                  : e.target.value === '/ready'
                    ? '/ready'
                    : '/health',
            })
          }
        >
          <option value="/health">GET /health</option>
          <option value="/ready">GET /ready</option>
          <option value="/missing">GET /missing (unmatched)</option>
        </NativeSelect>
      </Label>
      <Label className="grid gap-2">
        Mock example
        <Textarea
          disabled={pending}
          value={values.example}
          className="min-h-32 font-mono"
          spellCheck={false}
          onChange={(e) => edit({ ...values, example: e.target.value })}
        />
      </Label>
      <p className="text-muted-foreground">
        Set ok to true for HTTP 200 or false for 503. To test retries, set failFirst to 1 or 2. All
        other fields are discarded.
      </p>
      <ExampleRows
        examples={values.examples}
        disabled={pending}
        edit={(examples) => edit({ ...values, examples })}
      />
      <UnmatchedTraffic history={history} values={values} edit={edit} disabled={pending} />
    </>
  );
}
