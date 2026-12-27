import type { VaultTidy } from '@mesa/core';
import { counted } from '@mesa/core/browser';
import { Archive, CircleCheck, ListChecks, RefreshCw, Undo2 } from 'lucide-react';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { SourceReviewPanel } from './SourceReviewPanel';
import { useSourceReviews } from './useSourceReviews';
import { useVaultTidy } from './useVaultTidy';

const REASONS: Record<VaultTidy['items'][number]['reason'], string> = {
  superseded: 'Replaced by a newer decision:',
  duplicate: 'Says much the same as a newer note:',
};

/**
 * Tidy up: the notes `mesa vault tidy` proposes, each with why, for the person to read, pick and
 * archive, and an undo of what was just archived. Nothing is picked at first.
 */
export function VaultTidyPanel(props: {
  project: string;
  cited: boolean;
  onSelect: (path: string) => void;
  /** Lists the vault again once notes moved. */
  onMoved: () => Promise<void>;
}) {
  const { list, picked, toggle, chosen, archived, said, busy, look, reviewed, archive, undo } =
    useVaultTidy(props.project, props.onMoved);
  const automatic = useSourceReviews(props.project, 0, props.cited);
  const reviews = props.cited ? automatic.reviews : (list?.reviews ?? []);
  const sync = async (action: () => Promise<void>) => {
    await action();
    if (props.cited) await automatic.refresh();
  };
  const open = (path: string, label = path) => (
    <Button
      data-testid="vault-tidy-open"
      title={path}
      variant="link"
      className="h-auto max-w-full justify-start p-0 text-left text-xs transition-colors"
      onClick={() => props.onSelect(path)}
    >
      <span className="truncate">{label}</span>
    </Button>
  );
  return (
    <section
      data-testid="vault-tidy-panel"
      aria-label="Tidy up"
      className="rounded-lg border bg-card px-5"
    >
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1 py-3">
        <h3 className="flex items-center gap-2 text-base font-semibold">
          <ListChecks aria-hidden className="size-4" />
          Tidy up
        </h3>
        <Muted size="xs" className="mr-auto">
          {list || reviews.length
            ? `${counted(reviews.length, 'review')} pending`
            : 'Check sources, conflicting decisions and notes to archive.'}
        </Muted>
        <Button
          data-testid="vault-tidy-look"
          className="transition-colors"
          variant="outline"
          size="sm"
          disabled={busy}
          onClick={() => void sync(look)}
        >
          <RefreshCw aria-hidden /> {busy ? 'Checking...' : list ? 'Look again' : 'Find notes'}
        </Button>
      </div>
      {(said || archived.length > 0) && (
        <div className="flex flex-wrap items-center gap-3 border-t py-3 text-sm">
          {said && (
            <p
              role={said.failed ? 'alert' : 'status'}
              className={said.failed ? 'text-destructive' : undefined}
            >
              {said.text} {said.receipt && open(said.receipt, 'View receipt')}
            </p>
          )}
          {archived.length > 0 && (
            <Button
              data-testid="vault-tidy-undo"
              variant="outline"
              size="sm"
              disabled={busy}
              onClick={() => void undo()}
            >
              <Undo2 aria-hidden /> Undo the last archive
            </Button>
          )}
        </div>
      )}
      {reviews.map((review) => (
        <SourceReviewPanel
          key={review.id}
          review={review}
          onSelect={props.onSelect}
          done={(receipt) => sync(() => reviewed(receipt))}
        />
      ))}
      {list?.total === 0 && !reviews.length && (
        <p role="status" className="flex items-center gap-2 border-t py-5 text-sm">
          <CircleCheck aria-hidden className="size-4 text-state-done" />
          Nothing to tidy up. No pending reviews or archive suggestions.
        </p>
      )}
      {list && list.total > 0 && (
        <>
          <ul className="max-h-80 space-y-3 overflow-auto border-t py-4 text-sm">
            {list.items.map((item) => (
              <li key={item.path} data-testid="vault-tidy-item" className="flex items-start gap-2">
                <Checkbox
                  aria-label={`Pick ${item.path}`}
                  className="mt-0.5"
                  disabled={busy}
                  checked={picked.has(item.path)}
                  onCheckedChange={() => toggle(item.path)}
                />
                <div className="min-w-0">
                  {open(item.path)}
                  <p>
                    {REASONS[item.reason]} {open(item.keep)}
                  </p>
                </div>
              </li>
            ))}
          </ul>
          <Button
            className="mb-4 transition-colors"
            data-testid="vault-tidy-archive"
            variant="outline"
            size="sm"
            disabled={busy || chosen.length === 0}
            onClick={() => void archive()}
          >
            <Archive aria-hidden />{' '}
            {chosen.length === 0
              ? 'Pick notes to archive'
              : `Archive ${counted(chosen.length, 'note')}`}
          </Button>
        </>
      )}
    </section>
  );
}
