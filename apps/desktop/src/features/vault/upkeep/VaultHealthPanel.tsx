import type { VaultHealth } from '@mesa/core';
import { ScanSearch } from 'lucide-react';
import { startTransition, useActionState } from 'react';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useCall } from '@/lib/calls/useCommand';

/** An explicit read-only check; the containing VaultContent remounts when its profile changes. */
export function VaultHealthPanel({ onSelect }: { onSelect: (path: string) => void }) {
  const call = useCall();
  const [{ report, error }, check, checking] = useActionState(
    async (): Promise<{ report?: VaultHealth; error?: string }> => {
      const result = await call('vault.health');
      return result.ok ? { report: result.data } : { error: result.error.message };
    },
    {},
  );
  return (
    <section
      data-testid="vault-health-panel"
      aria-label="Vault health"
      className="space-y-3 rounded-lg border bg-card/40 px-4 py-2.5"
    >
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <h3 className="text-sm font-medium">Vault health</h3>
        <Muted size="xs" className="mr-auto">
          Check links and note metadata. Your files stay as they are.
        </Muted>
        <Button
          data-testid="vault-health-check"
          variant="outline"
          size="sm"
          disabled={checking}
          onClick={() => startTransition(check)}
        >
          <ScanSearch aria-hidden /> {checking ? 'Checking...' : 'Check health'}
        </Button>
      </div>
      {!checking && error && (
        <p role="alert" className="text-sm text-destructive">
          {error}
        </p>
      )}
      {!checking && report && (
        <>
          <p role="status" className="text-sm">
            {report.findings.length === 0
              ? 'No findings'
              : `${report.findings.length} ${report.findings.length === 1 ? 'finding' : 'findings'}`}{' '}
            in {report.checked} checked Markdown files.
          </p>
          {report.findings.length > 0 && (
            <ul className="max-h-80 space-y-3 overflow-auto text-sm">
              {report.findings.map((finding) => (
                <li key={`${finding.path}:${finding.line}:${finding.column}:${finding.kind}`}>
                  <Button
                    data-testid="vault-health-path"
                    variant="link"
                    className="h-auto max-w-full justify-start whitespace-normal break-all p-0 font-mono text-xs"
                    onClick={() => onSelect(finding.path)}
                  >
                    {finding.path}
                    {finding.line ? `:${finding.line}` : ''}
                  </Button>
                  <p>{finding.message}</p>
                </li>
              ))}
            </ul>
          )}
          <details className="text-sm text-muted-foreground">
            <summary>What this checks</summary>
            <ul className="mt-2 list-disc space-y-1 pl-5">
              {report.limitations.map((limit) => (
                <li key={limit}>{limit}</li>
              ))}
            </ul>
          </details>
          <Muted>Results reflect the last check. Check again after editing notes.</Muted>
        </>
      )}
    </section>
  );
}
