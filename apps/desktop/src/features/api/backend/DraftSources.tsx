import type { ApiDraft } from '@mesa/core/browser';
import { use } from 'react';
import { CopyField } from '@/components/controls/CopyField';
import { Button } from '@/components/ui/button';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { SessionFilesContext } from '@/features/sessions/pane/files/sessionFiles';

/** The files the requests came from, each with its revision and diff in the session. */
export function DraftSources({
  sources,
  session,
}: {
  sources: ApiDraft['sources'];
  session: string;
}) {
  const files = use(SessionFilesContext);
  return sources.map(({ path, revision, deleted }) => (
    <div key={path} className="flex min-w-0 items-center gap-1">
      <Button
        variant="link"
        size="sm"
        className="min-w-0"
        disabled={!files || deleted}
        onClick={() => files?.open(session, { path })}
        title={path}
      >
        <span className="truncate">{path}</span>
      </Button>
      {revision && (
        <Popover key={revision}>
          <PopoverTrigger asChild>
            <Button
              variant="link"
              size="xs"
              className="font-mono"
              aria-label={`Show revision for ${path}`}
            >
              {revision.slice(0, 8)}
            </Button>
          </PopoverTrigger>
          <PopoverContent aria-label="Source revision" className="grid gap-2 text-sm">
            <p className="break-all font-mono">{path}</p>
            <p>SHA-256 of the file when Mesa prepared these requests</p>
            <CopyField value={revision} multiline />
          </PopoverContent>
        </Popover>
      )}
      {deleted
        ? 'Deleted'
        : files && (
            <Button
              variant="ghost"
              size="sm"
              onClick={() => files.open(session, { path, view: 'changes' })}
            >
              Diff
            </Button>
          )}
    </div>
  ));
}
