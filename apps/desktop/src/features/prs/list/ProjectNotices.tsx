import type { PrList, PrSetupRow } from '@mesa/core';
import { PR_CLIS } from '@mesa/core/browser';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';

/**
 * What the list could not show, by project: one whose CLI is not ready, with Set up, one that
 * failed to read, one with some pull requests that did not, and the ones with nothing for me.
 */
export function ProjectNotices(props: {
  list: Pick<PrList, 'blocked' | 'problems' | 'quiet' | 'missing'>;
  onSetup: (row: PrSetupRow) => void;
}) {
  const { blocked, problems, quiet, missing = [] } = props.list;
  if (blocked.length + problems.length + quiet.length + missing.length === 0) return null;
  return (
    <div className="grid gap-2 px-2 pt-6 pb-2">
      {blocked.map((row) => (
        <div
          key={row.project}
          data-testid="pr-setup-row"
          className="flex items-center gap-3 text-[13px]"
        >
          <span className="min-w-0 truncate">
            <span className="font-medium">{row.project}</span>{' '}
            <span className="text-muted-foreground">
              Connect {row.provider ? PR_CLIS[row.provider].name : 'its host'} to see its pull
              requests
            </span>
          </span>
          <Button size="xs" variant="outline" onClick={() => props.onSetup(row)}>
            Set up
          </Button>
        </div>
      ))}
      {problems.map(({ project, reason }) => (
        <p key={project} data-testid="pr-problem" className="text-[13px]">
          <span className="font-medium">{project}</span>{' '}
          <span className="text-state-failed">{reason}</span>
        </p>
      ))}
      {missing.map(({ project, reason }) => (
        <p key={project} data-testid="pr-missing" className="text-[13px]">
          <span className="font-medium">{project}</span>{' '}
          <span className="text-muted-foreground">{reason}</span>
        </p>
      ))}
      {quiet.length > 0 && (
        <Muted size="xs">No open pull requests for you in {quiet.join(', ')}</Muted>
      )}
    </div>
  );
}
