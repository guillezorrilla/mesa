import type { ApiRequest } from '@mesa/core/browser';
import { FactList } from '@/components/lists/FactList';
import { Button } from '@/components/ui/button';
import { DraftDetails } from './DraftDetails';
import type { Review } from './reconcile';

const FIELDS: [label: string, read: (row: ApiRequest) => string][] = [
  ['Name', (row) => row.name],
  ['Method', (row) => row.method],
  ['URL', (row) => row.url],
  ['Folder', (row) => row.folder],
  ['Headers', (row) => row.headers.map((h) => `${h.key}: ${h.value}`).join('\n')],
  ['Body', (row) => row.body],
  ['Tests', (row) => (row.checks ?? []).map((check) => JSON.stringify(check)).join('\n')],
  ['Notes', (row) => row.description],
];

function outcome({ mine, incoming }: Review) {
  if (!incoming) return 'retired. Your request is still here.';
  if (incoming.id !== mine.id) return `moved to ${incoming.name}. Your edits are intact.`;
  return 'changed. Your edits are intact.';
}

/** One operation whose source and local request disagree, and the two ways to settle it. */
export function ReviewRow({
  item,
  resolve,
}: {
  item: Review;
  resolve: (item: Review, accept: boolean) => void;
}) {
  const { mine, incoming } = item;
  return (
    <li className="flex flex-wrap items-center gap-2 rounded-md bg-background px-2 py-1">
      <span className="min-w-0 break-words">
        {mine.name} {outcome(item)}
      </span>
      {incoming && (
        <DraftDetails summary="Review update">
          <p>Accept keeps your edited parameters, body, headers, settings and tests.</p>
          <FactList
            facts={FIELDS.filter(([, read]) => read(mine) !== read(incoming)).map(
              ([label, read]) =>
                [
                  label,
                  <span key={label} className="grid gap-1 font-mono">
                    <span>Yours: {read(mine) || 'none'}</span>
                    <span>Source: {read(incoming) || 'none'}</span>
                  </span>,
                ] as const,
            )}
          />
        </DraftDetails>
      )}
      <Button variant="outline" size="xs" onClick={() => resolve(item, false)}>
        Keep mine
      </Button>
      <Button variant="ghost" size="xs" onClick={() => resolve(item, true)}>
        {incoming ? 'Accept update' : 'Remove retired request'}
      </Button>
    </li>
  );
}
