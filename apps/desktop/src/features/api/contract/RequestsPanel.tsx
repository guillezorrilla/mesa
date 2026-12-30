import type { ApiContractReview } from '@mesa/core/browser';
import { MenuRow } from '@/components/controls/MenuRow';
import { Operation } from './Operation';

/** The requests a new collection would hold. A row opens that operation's documentation. */
export function RequestsPanel({
  review,
  open,
}: {
  review: ApiContractReview;
  open: (route: string) => void;
}) {
  return (
    <>
      <p className="text-muted-foreground">
        Creates a separate draft with empty headers and bodies. Set <code>{'{{baseUrl}}'}</code> and
        path variables before sending.
      </p>
      <ul className="divide-y border-y">
        {review.operations.map((route) => (
          <li key={route}>
            <MenuRow
              title="Show documentation"
              className="h-auto flex-col items-start gap-1 whitespace-normal rounded-none py-2 text-left focus-visible:ring-inset"
              onClick={() => open(route)}
            >
              <Operation route={route} />
              <span className="pl-16 font-mono text-muted-foreground text-xs">
                {review.templates[route]}
              </span>
            </MenuRow>
          </li>
        ))}
      </ul>
    </>
  );
}
