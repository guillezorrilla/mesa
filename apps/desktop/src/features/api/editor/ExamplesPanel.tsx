import type { ApiExample } from '@mesa/core/browser';
import { X } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { Input } from '@/components/ui/input';
import { HeaderList } from './response/HeaderList';

/** The responses saved with a request, which the mock server answers with. */
export function ExamplesPanel({
  examples = [],
  change,
}: {
  examples?: ApiExample[];
  change: (examples: ApiExample[]) => void;
}) {
  return (
    <section aria-labelledby="api-examples" className="mt-3 grid gap-2">
      <h4 id="api-examples" className="font-medium">
        Saved examples
      </h4>
      {examples.length ? (
        <ul className="divide-y rounded-md border">
          {examples.map((item, i) => (
            <li key={item.id} className="px-3 py-2">
              <div className="flex items-center gap-2">
                <Input
                  size="sm"
                  aria-label={`Example name ${i + 1}`}
                  value={item.name}
                  onChange={(event) =>
                    change(
                      examples.map((row) =>
                        row === item ? { ...row, name: event.target.value } : row,
                      ),
                    )
                  }
                />
                <span className="shrink-0 text-muted-foreground tabular-nums">
                  HTTP {item.status}
                </span>
                <IconButton
                  label={`Remove example ${item.name}`}
                  icon={X}
                  onClick={() => change(examples.filter((row) => row !== item))}
                />
              </div>
              <details className="mt-1 min-w-0">
                <summary className="cursor-pointer text-muted-foreground focus-visible:ring-2">
                  {item.method} {item.url}
                </summary>
                {!!item.responseHeaders?.length && <HeaderList headers={item.responseHeaders} />}
                <pre className="max-h-60 select-text overflow-auto whitespace-pre-wrap font-mono text-xs [overflow-wrap:anywhere]">
                  {item.responseBody || 'No response body.'}
                </pre>
              </details>
            </li>
          ))}
        </ul>
      ) : (
        <p className="text-muted-foreground">
          Save a response as an example to keep it with this request. The mock server answers with
          saved examples.
        </p>
      )}
    </section>
  );
}
