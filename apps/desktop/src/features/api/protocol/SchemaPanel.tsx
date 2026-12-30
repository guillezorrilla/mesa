import type { Result } from '@mesa/core';
import type { ApiQuery } from '@mesa/core/browser';
import { startTransition, useActionState, useId } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';
import { useCall } from '@/lib/calls/useCommand';

type SchemaRead = { source: string; result: Result<ApiQuery[]> };

function useSchema(source: string) {
  const call = useCall();
  return useActionState<SchemaRead | undefined>(async () => {
    const result = await call('api.schema', source);
    return { source, result };
  }, undefined);
}

type SchemaFile = { error: string; text?: never } | { text: string; name: string; error?: never };

function useSchemaFile() {
  return useActionState<SchemaFile | undefined, File>(async (_, selected) => {
    if (!selected.size || selected.size > 4 << 20)
      return { error: 'Choose a nonempty schema up to 4 MiB.' };
    try {
      const text = new TextDecoder('utf-8', { fatal: true }).decode(await selected.arrayBuffer());
      return { text, name: selected.name };
    } catch {
      return { error: 'Could not read this file as UTF-8.' };
    }
  }, undefined);
}

export function SchemaPanel({
  source,
  edit,
  insert,
  blank,
}: {
  source: string;
  edit: (value: string) => void;
  insert: (query: ApiQuery) => void;
  blank: boolean;
}) {
  const id = useId();
  const [read, inspect, pending] = useSchema(source);
  const [file, load, loading] = useSchemaFile();
  const result = read?.source === source ? read.result : undefined;
  return (
    <form action={inspect} className="space-y-2">
      {!source && (
        <div className="flex items-center gap-2">
          <Input
            type="file"
            accept=".json"
            aria-label="Schema file"
            disabled={loading}
            onChange={(event) => {
              const selected = event.target.files?.[0];
              event.target.value = '';
              if (selected) startTransition(() => load(selected));
            }}
          />
          {file?.text && !loading && (
            <Button
              size="sm"
              type="button"
              variant="outline"
              className="max-w-60"
              onClick={() => edit(file.text)}
            >
              <span className="truncate">Use {file.name}</span>
            </Button>
          )}
          <ErrorLine>{file?.error}</ErrorLine>
        </div>
      )}
      <label htmlFor={`${id}-local-schema`} className="grid gap-1">
        Local schema
        <Textarea
          id={`${id}-local-schema`}
          aria-label="Local schema"
          className="max-h-48 font-mono"
          spellCheck={false}
          placeholder="Paste introspection JSON with __schema"
          value={source}
          onChange={(e) => edit(e.target.value)}
        />
      </label>
      <Button size="sm" type="submit" variant="outline" disabled={pending || !source.trim()}>
        Read operations
      </Button>
      {result && !result.ok && <ErrorLine>{result.error.message}</ErrorLine>}
      {result?.ok && (
        <>
          {!blank && (
            <p className="text-muted-foreground">
              Clear the operation, its name and variables before inserting an operation.
            </p>
          )}
          <ul className="divide-y">
            {result.data.map((query) => (
              <li className="flex items-center gap-3 py-2" key={query.body}>
                <pre className="min-w-0 flex-1 overflow-auto">{query.body}</pre>
                <Button
                  size="sm"
                  variant="secondary"
                  type="button"
                  disabled={!blank}
                  onClick={() => insert(query)}
                >
                  Insert {query.name}
                </Button>
              </li>
            ))}
          </ul>
        </>
      )}
    </form>
  );
}
