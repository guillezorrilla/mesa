import type { Company } from './company';
import { managedName, managedValue } from './managedWords';

/** What a company sets, by name, each with its value in words. */
export function ManagedList({ company, keys }: { company: Company; keys: readonly string[] }) {
  return (
    <dl data-testid="managed-list" className="divide-y rounded-lg border bg-card/60">
      {keys.map((key) => (
        <div key={key} className="flex items-center justify-between gap-4 px-4 py-2 text-sm">
          <dt className="shrink-0">{managedName(key)}</dt>
          <dd className="min-w-0 break-words text-right text-muted-foreground">
            {managedValue(company, key)}
          </dd>
        </div>
      ))}
    </dl>
  );
}
