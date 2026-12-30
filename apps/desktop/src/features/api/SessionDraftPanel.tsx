import { Boxes } from 'lucide-react';
import { use } from 'react';
import { Button } from '@/components/ui/button';
import { usePlace } from '@/lib/place/usePlace';
import { SessionDraftRow } from './backend/SessionDraftRow';
import type { DraftTarget } from './backend/useSessionDraft';
import { copyDraft, OpenSessionDraft } from './sessionDraft';
import { type HandoffFile, useSessionHandoff } from './sharing/useSessionHandoff';

type Props = DraftTarget & { onLogs?: () => void };

export function SessionDraftPanel(props: Props) {
  const open = use(OpenSessionDraft);
  const { machine } = usePlace();
  if (!open) return null;
  const { session, project, checkout, branch, changes } = props;
  const target = JSON.stringify([machine, session, project, checkout, branch]);
  const files = changes.filter(
    (change) =>
      !change.conflicted &&
      change.index !== 'D' &&
      change.workingTree !== 'D' &&
      /\.mesa-api\.json$/i.test(change.path),
  );
  return (
    <>
      <SessionDraftRow key={target} {...props} />
      {files.length > 0 && (
        <div className="max-h-36 shrink-0 overflow-auto border-b px-3 py-2">
          {files.slice(0, 4).map(({ path }) => (
            <HandoffRow key={JSON.stringify([target, path])} {...props} path={path} />
          ))}
          {files.length > 4 && (
            <p className="text-xs text-muted-foreground">
              Showing the first four changed handoffs.
            </p>
          )}
        </div>
      )}
    </>
  );
}

function HandoffRow(props: HandoffFile) {
  const open = use(OpenSessionDraft);
  const result = useSessionHandoff(props);
  if (!result)
    return <p className="truncate text-xs text-muted-foreground">Reading {props.path}...</p>;
  if ('error' in result)
    return (
      <p className="truncate text-xs text-muted-foreground" title={result.error}>
        {props.path} - {result.error}
      </p>
    );
  const count = result.data.collections.reduce((n, c) => n + c.requests.length, 0);
  return (
    <div className="grid gap-1">
      <span className="truncate text-xs text-muted-foreground" title={props.path}>
        {props.path}
      </span>
      <Button
        variant="outline"
        size="sm"
        className="justify-start"
        onClick={() => open?.(copyDraft(result))}
      >
        <Boxes />
        Open in API Studio{' '}
        <span className="ml-auto text-muted-foreground">
          {count} {count === 1 ? 'request' : 'requests'}
        </span>
      </Button>
    </div>
  );
}
