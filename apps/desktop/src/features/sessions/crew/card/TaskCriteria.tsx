import type { Task } from '@mesa/core';
import { CopyField } from '@/components/controls/CopyField';

const ink = {
  passed: 'text-state-done',
  failed: 'text-state-failed',
  stale: 'text-state-waiting',
  unchecked: 'text-muted-foreground',
};

export function TaskCriteria({ rows }: { rows: NonNullable<Task['criteria']> }) {
  const verified = rows.filter((row) => row.status === 'passed').length;
  return (
    <section
      aria-label="Acceptance criteria"
      className="ml-6.5 grid min-w-0 gap-1.5 border-t pt-2 text-xs"
    >
      <p className="font-medium">
        {verified} of {rows.length} verified
      </p>
      <ol className="grid min-w-0 gap-1.5">
        {rows.map(({ text, kind, required, status, evidence }, index) => {
          const label = (
            <>
              <span className="font-medium">
                {index + 1}. {text}
              </span>
              <span className="mt-0.5 flex flex-wrap items-center gap-x-2">
                <span className={ink[status]}>{status}</span>
                <span className="text-muted-foreground">
                  {required ? 'Required' : 'Optional'} {kind}
                </span>
                {evidence && <code title={evidence.revision}>{evidence.revision.slice(0, 8)}</code>}
              </span>
            </>
          );
          return (
            // biome-ignore lint/suspicious/noArrayIndexKey: a criterion is identified by its fixed position.
            <li key={index} className="min-w-0 wrap-anywhere">
              {evidence ? (
                <details>
                  <summary className="cursor-pointer rounded-sm focus-visible:outline-2 focus-visible:outline-ring">
                    {label}
                  </summary>
                  <div className="mt-1.5 grid min-w-0 gap-1.5 border-l pl-2">
                    <p>{evidence.assertion}</p>
                    <p className="text-muted-foreground">
                      Reported {evidence.result} by {evidence.by} on{' '}
                      <code>{evidence.revision}</code>
                    </p>
                    <CopyField value={evidence.source} multiline />
                  </div>
                </details>
              ) : (
                <div className="pl-3">{label}</div>
              )}
            </li>
          );
        })}
      </ol>
    </section>
  );
}
