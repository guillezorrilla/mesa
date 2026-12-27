import type { VaultTidy } from '@mesa/core';
import { counted } from '@mesa/core/browser';
import { Archive, ListChecks, Undo2 } from 'lucide-react';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { SourceReviewPanel } from './SourceReviewPanel';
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
  onSelect: (path: string) => void;
  /** Lists the vault again once notes moved. */
  onMoved: () => Promise<void>;
}) {
  const { list, picked, toggle, chosen, archived, said, busy, look, reviewed, archive, undo } =
    useVaultTidy(props.project, props.onMoved);
  const open = (path: string) => (
    <Button
      data-testid="vault-tidy-open"
      variant="link"
      className="h-auto max-w-full justify-start whitespace-normal break-all p-0 text-left font-mono text-xs"
      onClick={() => props.onSelect(path)}
    >
      {path}
    </Button>
  );
  return (
    <section
      data-testid="vault-tidy-panel"
      aria-label="Tidy up"
      className="space-y-3 rounded-lg border bg-card/40 px-4 py-2.5"
    >
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <h3 className="text-sm font-medium">Tidy up</h3>
        <Muted size="xs" className="mr-auto">
          Check cited passages and look for decisions that disagree. Only notes you pick move to the
          archive.
        </Muted>
        <Button
          data-testid="vault-tidy-look"
          variant="outline"
          size="sm"
          disabled={busy}
          onClick={() => void look()}
        >
          <ListChecks aria-hidden /> {list ? 'Look again' : 'Find notes'}
        </Button>
      </div>
      {(said || archived.length > 0) && (
        <div className="flex flex-wrap items-center gap-3 text-sm">
          {said && (
            <p
              role={said.failed ? 'alert' : 'status'}
              className={said.failed ? 'text-destructive' : undefined}
            >
              {said.text} {said.receipt && open(said.receipt)}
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
      {list?.reviews?.map((review) => (
        <SourceReviewPanel
          key={review.id}
          review={review}
          onSelect={props.onSelect}
          done={reviewed}
        />
      ))}
      {list?.total === 0 && !list.reviews?.length && (
        <p role="status" className="text-sm">
          Nothing to tidy up. No pending reviews or archive suggestions.
        </p>
      )}
      {list && list.total > 0 && (
        <>
          <ul className="max-h-80 space-y-3 overflow-auto text-sm">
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
