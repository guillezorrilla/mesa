import type { ApiAsked } from '@mesa/core/browser';
import { TextLink } from '@/components/controls/TextLink';
import { Button } from '@/components/ui/button';

export function CoveragePanel({
  coverage,
  question,
  write,
  disabled,
  open,
}: {
  coverage: ApiAsked['coverage'];
  question: string;
  write: (value: string) => void;
  disabled: boolean;
  open: (path: string, line: number) => void;
}) {
  return (
    <section aria-label="Project tests" className="grid gap-1 text-sm">
      <h3 className="font-medium">Project tests</h3>
      <p className="text-xs text-muted-foreground">
        {coverage?.matches.length
          ? 'Matched by method and route. No repository tests ran.'
          : coverage
            ? 'No matching route found. Coverage is unknown.'
            : 'Coverage unknown. Choose a project and attach a current request to find tests.'}
      </p>
      {coverage?.matches.map(({ path, line, status }) => (
        <div key={`${path}:${line}`} className="min-w-0 break-all">
          <TextLink href={`${path}:${line}`} disabled={disabled} onOpen={() => open(path, line)}>
            {path}:{line}
          </TextLink>
          {status && ` (HTTP ${status})`}
        </div>
      ))}
      {!!coverage?.gaps.length && <h4 className="mt-1 font-medium">Cases to verify</h4>}
      {coverage?.gaps.map((gap) => (
        <div key={gap} className="flex items-center justify-between gap-2">
          <span>{gap}</span>
          <Button
            type="button"
            size="sm"
            variant="ghost"
            disabled={disabled || question.includes(gap)}
            onClick={() => write([question, gap].filter(Boolean).join('\n'))}
          >
            Add to question
          </Button>
        </div>
      ))}
    </section>
  );
}
