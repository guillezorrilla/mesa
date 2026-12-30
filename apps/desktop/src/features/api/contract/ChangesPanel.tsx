import type { ApiContractReview } from '@mesa/core/browser';
import { Notice } from '@/components/status/Notice';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Label } from '@/components/ui/label';
import { Operation } from './Operation';

export function ChangesPanel({
  native,
  append,
  review,
  collection,
  selected,
  setSelected,
}: {
  native: boolean;
  append: () => void;
  review: ApiContractReview;
  collection?: string;
  selected: string[];
  setSelected: (selected: string[]) => void;
}) {
  const { changed, files, breaking, added, lint, comparison } = review;
  return (
    <div className="grid min-w-0 gap-4">
      {breaking.length ? (
        <Notice title={`Breaking changes (${breaking.length})`} tone="warning">
          <ul className="grid gap-1">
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
          <ul className="mt-2 divide-y border-y">
            {added.map((route) => (
              <li key={route} className="py-2">
                <Operation route={route} />
              </li>
            ))}
          </ul>
        </section>
      )}
      {comparison && (
        <section>
          <h3 className="font-medium">Route comparison with {collection}</h3>
          <p className="mt-1 text-muted-foreground">
            {comparison.missing.length} missing from this collection, {comparison.unmatched}{' '}
            unmatched or duplicate requests.
          </p>
          <ul className="mt-2 divide-y border-y empty:hidden">
            {comparison.missing.map((route) => (
              <li key={route} className="py-2">
                {native ? (
                  <Operation route={route} />
                ) : (
                  <Label className="leading-snug">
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
                    <Operation route={route} />
                  </Label>
                )}
              </li>
            ))}
          </ul>
          {!native && comparison.missing.length > 0 && (
            <Button
              type="button"
              className="mt-2 h-auto max-w-full whitespace-normal"
              variant="outline"
              size="sm"
              disabled={!selected.length}
              onClick={append}
            >
              Add missing requests as drafts
            </Button>
          )}
        </section>
      )}
      {lint.length > 0 && (
        <section>
          <h3 className="font-medium">Lint findings</h3>
          <ul className="mt-2 divide-y border-y">
            {lint.map((line) => (
              <li key={line} className="py-2">
                {line}
              </li>
            ))}
          </ul>
        </section>
      )}
      <p className="text-xs text-muted-foreground">
        Reviewed {files} {files === 1 ? 'file' : 'files'} for removed operations and response codes,
        changed JSON response types, new required parameters, request bodies and top-level JSON
        fields.
      </p>
    </div>
  );
}
