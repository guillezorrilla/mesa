import { nameColor } from '@/lib/text/nameColor';

/** The epic, project, List or milestone a ticket is part of, in one color for the same one. */
export function PartBadge({ part }: { part: { kind: string; name: string } }) {
  return (
    <span
      title={`${part.kind}: ${part.name}`}
      data-testid="part-badge"
      className="inline-block max-w-full truncate rounded-md px-2 py-0.5 text-foreground text-xs"
      style={{ backgroundColor: `color-mix(in oklab, ${nameColor(part.name)} 28%, transparent)` }}
    >
      {part.name}
    </span>
  );
}
