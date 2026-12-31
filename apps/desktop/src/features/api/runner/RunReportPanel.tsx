import type { ApiCollection, ApiRunReport } from '@mesa/core/browser';
import { Download } from 'lucide-react';
import { CopyField } from '@/components/controls/CopyField';
import { ErrorLine } from '@/components/status/ErrorLine';
import { useToast } from '@/components/status/Toast';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table';

import { useCall } from '@/lib/calls/useCommand';
import { useSaveText } from '@/lib/calls/useSaveText';
import { LoadReport } from './LoadReport';

const states = {
  passed: 'Passed',
  failed: 'Failed',
  bailed: 'Stopped at first failure',
  cancelled: 'Cancelled',
  timeout: 'Run timed out',
};
const errors = {
  request: 'Request failed',
  capture: 'Could not capture value',
  cancelled: 'Cancelled',
  timeout: 'Time limit reached',
  condition: 'The response does not fit the condition for the next request',
  limit: 'Stopped after 1000 requests. Check what repeats them.',
};

export function RunReportPanel({
  report,
  collection,
  rerun,
}: {
  report: ApiRunReport;
  collection: ApiCollection;
  rerun?: (report: ApiRunReport) => void;
}) {
  const save = useSaveText();
  const call = useCall();
  const toast = useToast();
  async function convert(format: 'junit' | 'html') {
    const result = await call('api.report', { format, report });
    if (!result.ok) return toast(result.error.message);
    await save(`api-run-report.${format === 'junit' ? 'xml' : 'html'}`, result.data.text);
  }
  const json = JSON.stringify(report, null, 2);
  const ran = report.load?.requests ?? report.steps.length;
  const skipped = report.steps.filter((step) => step.skipped).length;
  const passed = ran - report.failed - skipped;
  const left = report.planned - ran;
  return (
    <>
      <div className="flex flex-wrap items-center gap-3">
        <p role="status" className="flex flex-wrap items-baseline gap-3">
          <strong>Last run - {states[report.state]}</strong>
          <span className="text-muted-foreground tabular-nums">
            {passed} of {report.planned} passed, {report.failed} failed
            {skipped > 0 && `, ${skipped} skipped`}
            {left > 0 && `, ${left} not run`}
          </span>
        </p>
        {rerun && report.steps.some((step) => !step.passed) && (
          <Button type="button" size="sm" variant="outline" onClick={() => rerun(report)}>
            Rerun failed
          </Button>
        )}
        {/* One group, so the exports wrap together under the result and not one by one. */}
        <div className="ml-auto flex flex-wrap items-center justify-end gap-2">
          <Button
            type="button"
            size="sm"
            variant="outline"
            onClick={() => void save('api-run-report.json', json)}
          >
            <Download aria-hidden />
            Export sanitized JSON
          </Button>
          {!report.load && (
            <>
              <Button
                type="button"
                size="sm"
                variant="outline"
                onClick={() => void convert('junit')}
              >
                Export JUnit
              </Button>
              <Button
                type="button"
                size="sm"
                variant="outline"
                onClick={() => void convert('html')}
              >
                Export HTML
              </Button>
            </>
          )}
        </div>
      </div>
      {(report.state === 'cancelled' || report.state === 'timeout') && (
        <p className="text-muted-foreground">
          A request already sent may still have changed the server. Check before running again.
        </p>
      )}
      {report.load ? (
        <LoadReport load={report.load} collection={collection} />
      ) : (
        <Table aria-label="Run results" className="tabular-nums">
          <TableHeader className="bg-panel">
            <TableRow>
              <TableHead>Row</TableHead>
              <TableHead>Request</TableHead>
              <TableHead>HTTP</TableHead>
              <TableHead>Time</TableHead>
              <TableHead>Checks</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {report.steps.map((step, i) => (
              // biome-ignore lint/suspicious/noArrayIndexKey: a rule can repeat a request, and a report never moves.
              <TableRow key={i}>
                <TableCell>{step.row}</TableCell>
                <TableCell className="max-w-44 whitespace-normal break-words">
                  {collection.requests[step.requestIndex]?.folder && (
                    <span className="text-muted-foreground">
                      {collection.requests[step.requestIndex]?.folder}/
                    </span>
                  )}
                  {collection.requests[step.requestIndex]?.name}
                </TableCell>
                <TableCell>
                  {step.statusView && step.status ? (
                    <Badge variant="secondary">HTTP {step.status}</Badge>
                  ) : (
                    (step.status ?? '-')
                  )}
                </TableCell>
                <TableCell>
                  {step.elapsedMs == null ? '-' : `${step.elapsedMs} ms`}
                  {step.waitMs && <p className="text-muted-foreground">Waited {step.waitMs} ms</p>}
                </TableCell>
                <TableCell className="min-w-40 whitespace-normal break-words">
                  {step.error && (
                    <ErrorLine>
                      {errors[step.error]}
                      {step.status != null &&
                        (step.error === 'cancelled' || step.error === 'timeout') &&
                        ' after response'}
                    </ErrorLine>
                  )}
                  {step.skipped ? 'Skipped' : !step.error && !step.outcomes.length && 'No checks'}
                  {step.outcomes.map((check, i) => (
                    // biome-ignore lint/suspicious/noArrayIndexKey: The immutable report can contain identical checks.
                    <div key={i}>
                      {check.passed ? (
                        <p className="text-state-done">Passed - {check.label}</p>
                      ) : (
                        <ErrorLine>Failed - {check.label}</ErrorLine>
                      )}
                    </div>
                  ))}
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      )}
      <details className="min-w-0">
        <summary className="mb-2 cursor-pointer text-sm focus-visible:outline-ring">
          Sanitized JSON report
        </summary>
        <CopyField multiline value={json} testId="api-run-json" />
      </details>
    </>
  );
}
