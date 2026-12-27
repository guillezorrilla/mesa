import type { JoinedLibrary } from '@mesa/core';
import { timeAgo } from '@mesa/core/browser';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { Notice } from '@/components/status/Notice';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import { useCommand } from '@/lib/calls/useCommand';
import { useNow } from '@/lib/time/useNow';
import { approvedWords } from '../libraryWords';

/** Every version of a company Skill, who made it and who approved it, and the way back to one. */
export function HistoryDialog(props: {
  library: JoinedLibrary;
  skill: string;
  busy: boolean;
  onClose: () => void;
  /** Makes the own copy of that version's text, to propose. */
  onTakeBack: (version: number) => void;
}) {
  const now = useNow();
  const { library, skill } = props;
  const history = useCommand('library.history', { skill });
  const versions = history.data?.versions;
  return (
    <Dialog open onOpenChange={(open) => !open && props.onClose()}>
      <DialogContent
        data-testid="library-history"
        size="large"
        className="max-h-[calc(100dvh-2rem)] grid-rows-[auto_minmax(0,1fr)]"
      >
        <DialogHeader>
          <DialogTitle>History of {skill}</DialogTitle>
          <DialogDescription>
            Every change, who made it and who approved it. Going back is a change too: this Mac uses
            the older text at once, and you propose it for everyone.
          </DialogDescription>
          {history.data?.missing && (
            <Notice tone="warning" title={history.data.missing} onRetry={history.refresh} />
          )}
        </DialogHeader>
        {versions ? (
          <ol className="min-h-0 divide-y overflow-y-auto rounded-lg border">
            {versions.map((version, at) => (
              <li key={version.version} className="flex items-center gap-3 px-3 py-2.5">
                <div className="min-w-0 flex-1">
                  <p className="break-words text-sm font-medium">{version.title}</p>
                  <Muted size="xs">
                    {version.author},{' '}
                    {approvedWords(library, { ...version, number: version.version })}
                    {version.at && `, ${timeAgo(version.at, now)}`}
                    {version.url && (
                      <>
                        {' '}
                        <ExternalLink href={version.url}>Pull request</ExternalLink>
                      </>
                    )}
                  </Muted>
                </div>
                {at > 0 && (
                  <Button
                    size="sm"
                    variant="outline"
                    disabled={props.busy}
                    onClick={() => props.onTakeBack(version.version)}
                  >
                    Go back to this
                  </Button>
                )}
              </li>
            ))}
          </ol>
        ) : (
          <Muted>{history.error?.message ?? 'Reading the history...'}</Muted>
        )}
      </DialogContent>
    </Dialog>
  );
}
