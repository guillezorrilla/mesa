import { ExternalLink } from '@/components/controls/ExternalLink';
import { Muted } from '@/components/text/Muted';
import type { Cloud } from './clouds/cloud';

/** What a machine costs there, when that was read, and the cloud's own pages. */
export function CostBox({ name, cost }: { name: string; cost: NonNullable<Cloud['cost']> }) {
  return (
    <section aria-label="What it costs" className="space-y-1 rounded-lg border px-4 py-3">
      <p className="font-medium text-sm">{cost.title}</p>
      <Muted size="xs">{cost.line}</Muted>
      <Muted size="xs">
        It costs money for as long as it exists. {name}'s own prices:{' '}
        {cost.prices.map(([label, url], index) => (
          <span key={url}>
            {index > 0 && ', '}
            <ExternalLink href={url}>{label}</ExternalLink>
          </span>
        ))}
        .
      </Muted>
    </section>
  );
}
