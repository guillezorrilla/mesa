import type { ApiImport, ApiWorkspace } from '@mesa/core/browser';
import { useState, useTransition } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';
import { useCall } from '@/lib/calls/useCommand';

function copyName(name: string, list: { name: string }[]) {
  const base = name.trim() || 'Untitled';
  let title = base;
  for (let i = 2; list.some((row) => row.name === title); i++) title = `${base} (${i})`;
  return title;
}

function useImport(workspace: ApiWorkspace) {
  const call = useCall();
  const [pending, start] = useTransition();
  const [error, setError] = useState('');
  const [preview, setPreview] = useState<ApiImport>();
  const [source, setSource] = useState('');
  function read(file: File) {
    start(async () => {
      setError('');
      setSource('');
      if (file.size > 8 * 1024 * 1024) {
        setError('Choose a file up to 8 MB.');
        return;
      }
      try {
        setSource(await file.text());
      } catch {
        setError('Could not read this file.');
      }
    });
  }
  function inspect() {
    start(async () => {
      setError('');
      const result = await call('api.import', source);
      if (!result.ok) {
        setError(result.error.message);
        return;
      }
      const data = result.data;
      setPreview({
        ...data,
        collections: data.collections.map((c) => ({
          ...c,
          name: copyName(c.name, workspace.collections),
        })),
        environments: data.environments.map((e) => ({
          ...e,
          name: copyName(e.name, workspace.environments),
        })),
      });
    });
  }
  return {
    pending,
    error,
    preview,
    source,
    setSource,
    read,
    inspect,
    back: () => setPreview(undefined),
  };
}

export function ImportDialog({
  workspace,
  add,
  close,
}: {
  workspace: ApiWorkspace;
  add: (items: ApiImport) => void;
  close: () => void;
}) {
  const state = useImport(workspace);
  const { preview, pending } = state;
  return (
    <ActionDialog
      title={preview ? 'Review import' : `Import into ${workspace.name}`}
      testId="api-import"
      description={
        preview
          ? 'Existing items stay unchanged. Review the draft before saving it to your profile.'
          : 'Choose a Postman 2.1 collection, Postman environment or OpenAPI 3 file, or paste JSON or YAML.'
      }
      onCancel={close}
      error={state.error}
      aside={
        preview && (
          <Button type="button" variant="ghost" onClick={state.back}>
            Back
          </Button>
        )
      }
      submit={{
        testId: 'api-import-submit',
        label: pending ? 'Reading...' : preview ? 'Add to workspace' : 'Preview import',
        disabled: pending || !state.source.trim(),
      }}
      onSubmit={() => {
        if (!preview) return state.inspect();
        add(preview);
        close();
      }}
    >
      <div className="grid gap-3 text-sm">
        {preview ? (
          <>
            {preview.collections.map((c) => (
              <div key={c.id}>
                <strong>{c.name}</strong> · {c.requests.length} requests · {c.variables.length}{' '}
                variables
                <ul className="mt-2 max-h-52 overflow-auto">
                  {c.requests.map((r) => (
                    <li key={r.id} className="truncate py-1">
                      <span className="mr-2 font-mono text-xs">{r.method}</span>
                      {r.name}
                    </li>
                  ))}
                </ul>
              </div>
            ))}
            {preview.environments.map((e) => (
              <div key={e.id}>
                {e.name} · {e.variables.length} variables
              </div>
            ))}
            {preview.warnings.map((w) => (
              <p key={w} className="text-state-waiting">
                {w}
              </p>
            ))}
          </>
        ) : (
          <>
            <Input
              type="file"
              aria-label="Definition file"
              disabled={pending}
              accept=".json,.yaml,.yml"
              onChange={(e) => {
                const f = e.target.files?.[0];
                if (f) state.read(f);
                e.target.value = '';
              }}
            />
            <Textarea
              aria-label="API definition"
              spellCheck={false}
              className="h-52 font-mono text-xs"
              disabled={pending}
              value={state.source}
              placeholder="Paste a definition"
              onChange={(e) => state.setSource(e.target.value)}
            />
          </>
        )}
        <p className="text-muted-foreground text-xs">
          Remove sensitive data first. Saved definitions, including raw bodies, are stored as plain
          text. Scripts never run during import.
        </p>
      </div>
    </ActionDialog>
  );
}
