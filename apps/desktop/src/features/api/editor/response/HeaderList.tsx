import type { ApiPair } from '@mesa/core/browser';

export function HeaderList({ headers }: { headers: ApiPair[] }) {
  return (
    <dl className="divide-y text-[13px] [overflow-wrap:anywhere]">
      {headers.map(({ key, value }, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: HTTP permits repeated response headers.
        <div key={i} className="grid grid-cols-[minmax(0,1fr)_minmax(0,2fr)] gap-3 py-2">
          <dt className="text-muted-foreground">{key}</dt>
          <dd className="font-mono">{value}</dd>
        </div>
      ))}
    </dl>
  );
}
