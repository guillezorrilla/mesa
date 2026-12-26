import { Building2 } from 'lucide-react';

/** Marks a note as the company's, by its name. */
export function CompanyBadge({ name }: { name: string }) {
  return (
    <span
      data-testid="company-badge"
      className="ml-auto inline-flex max-w-32 shrink-0 items-center gap-1 rounded bg-state-working/10 px-1.5 py-0.5 font-normal text-state-working text-xs"
    >
      <Building2 aria-hidden className="size-3 shrink-0" />
      <span className="truncate">{name}</span>
    </span>
  );
}
