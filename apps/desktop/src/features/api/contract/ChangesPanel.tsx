import type { ApiContractReview } from '@mesa/core/browser';
import { Notice } from '@/components/status/Notice';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Label } from '@/components/ui/label';
import { CheckoutPanel } from './CheckoutPanel';
import type { useContract } from './useContract';

export function ChangesPanel({
  native,
  run,
  review,
  collection,
  selected,
  setSelected,
}: {
  native: boolean;
  run: ReturnType<typeof useContract>['run'];
  review: ApiContractReview;
  collection?: string;
  selected: string[];
  setSelected: (selected: string[]) => void;
}) {
  const { changed, files, breaking, added, lint, comparison } = review;
  return (
    <div className="grid gap-4">
      {breaking.length ? (
        <Notice title={`Breaking changes (${breaking.length})`} tone="warning">
          <ul>
            {breaking.map((line) => (
              <li key={line}>{line}</li>
            ))}
          </ul>
        </Notice>
      ) : (
        <p>
          {changed
            ? 'Files changed. No breaking changes detected by these checks.'
            : 'Specification files match the pinned revision.'}
        </p>
      )}
      {added.length > 0 && (
        <section>
          <h3 className="font-medium">New operations</h3>
          <ul className="mt-1 font-mono text-xs">
            {added.map((route) => (
              <li key={route}>{route}</li>
            ))}
          </ul>
        </section>
      )}
      {comparison && (
        <section className="rounded-md border bg-panel p-3">
          <h3 className="font-medium">Route comparison with {collection}</h3>
          <p>
            {comparison.missing.length} missing from this collection, {comparison.unmatched}{' '}
            unmatched or duplicate requests.
          </p>
          <ul className="mt-1 font-mono text-xs">
            {comparison.missing.map((route) => (
              <li key={route} className="py-1">
                {native ? (
                  route
                ) : (
                  <Label>
                    <Checkbox
                      checked={selected.includes(route)}
                      onCheckedChange={(checked) =>
                        setSelected(
                          checked === true
                            ? [...selected, route]
                            : selected.filter((item) => item !== route),
                        )
                      }
                    />
                    {route}
                  </Label>
                )}
              </li>
            ))}
          </ul>
          {!native && comparison.missing.length > 0 && (
            <Button
              type="button"
              className="mt-2"
              variant="outline"
              size="sm"
              disabled={!selected.length}
              onClick={() => run('append')}
            >
              Add missing requests as drafts
            </Button>
          )}
        </section>
      )}
      <CheckoutPanel key={review.snapshot} review={review} run={run} native={native} />
      {lint.length > 0 && (
        <section>
          <h3 className="font-medium">Lint findings</h3>
          <ul>
            {lint.map((line) => (
              <li key={line}>{line}</li>
            ))}
          </ul>
        </section>
      )}
      <p className="text-xs text-muted-foreground">
        Reviewed {files} {files === 1 ? 'file' : 'files'} for removed operations and response codes,
        new required parameters, request bodies and top-level JSON fields.
      </p>
    </div>
  );
}
