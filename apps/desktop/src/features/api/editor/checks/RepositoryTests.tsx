import { FolderSearch } from 'lucide-react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Spinner } from '@/components/status/Spinner';
import { Button } from '@/components/ui/button';
import { ProjectField } from '@/features/sessions/fields/ProjectField';
import { CoveragePanel } from '../../ask/CoveragePanel';
import type { useRepositoryTests } from './useRepositoryTests';

export function RepositoryTests({ scan }: { scan: ReturnType<typeof useRepositoryTests> }) {
  if (!scan) return <p>Repository lookup is unavailable.</p>;
  const { result, pending, project, checkout, find } = scan;
  return (
    <div className="grid gap-2">
      <div className="flex flex-wrap items-center gap-2">
        <ProjectField {...project} label="Repository project" compact disabled={pending} />
        {project.value && (
          <span className="min-w-0 truncate text-xs text-muted-foreground" title={checkout}>
            {checkout ?? 'Main checkout'}
          </span>
        )}
        <Button
          type="button"
          size="sm"
          variant="outline"
          className="ml-auto"
          onClick={find}
          disabled={!find || pending}
        >
          {pending ? <Spinner /> : <FolderSearch />}
          Find repository tests
        </Button>
      </div>
      <ErrorLine>{result?.error}</ErrorLine>
      {result?.coverage ? (
        <CoveragePanel
          coverage={result.coverage}
          question={scan.question}
          write={scan.write}
          disabled={!!scan.disabled}
          open={scan.open}
        />
      ) : (
        <p role="status" className="text-muted-foreground text-xs">
          {pending
            ? 'Looking for tests...'
            : result && !result.error
              ? 'Coverage unknown. This operation could not be matched.'
              : 'Choose a project to match tests by method and path. No repository code runs.'}
        </p>
      )}
    </div>
  );
}
