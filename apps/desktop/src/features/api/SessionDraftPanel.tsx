import type { GitChange } from '@mesa/core';
import { Boxes } from 'lucide-react';
import { use } from 'react';
import { Button } from '@/components/ui/button';
import { copyDraft, OpenSessionDraft } from './sessionDraft';
import { useSessionDraft } from './useSessionDraft';

type Target = { session: string; project: string; checkout?: string; revision: number };

export function SessionDraftPanel({ changes, ...target }: Target & { changes: GitChange[] }) {
  const open = use(OpenSessionDraft);
  if (!open) return null;
  const files = changes.filter(
    (change) =>
      !change.conflicted &&
      change.index !== 'D' &&
      change.workingTree !== 'D' &&
      (/(^|\/)(openapi|swagger)([.-][\w-]+)?\.(ya?ml|json)$/i.test(change.path) ||
        /\.mesa-api\.json$/i.test(change.path)),
  );
  if (!files.length) return null;
  return (
    <div className="max-h-36 shrink-0 overflow-auto border-b px-3 py-2">
      {files.slice(0, 4).map(({ path }) => (
        <SpecRow
          key={JSON.stringify([target.session, target.checkout, path])}
          {...target}
          path={path}
        />
      ))}
      {files.length > 4 && (
        <p className="text-xs text-muted-foreground">
          Showing the first four changed specifications.
        </p>
      )}
    </div>
  );
}

function SpecRow(props: Target & { path: string }) {
  const open = use(OpenSessionDraft);
  const result = useSessionDraft(props);
  if (!result)
    return <p className="truncate text-xs text-muted-foreground">Reading {props.path}...</p>;
  if ('error' in result)
    return (
      <p className="truncate text-xs text-muted-foreground" title={result.error}>
        {props.path} · {result.error}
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
