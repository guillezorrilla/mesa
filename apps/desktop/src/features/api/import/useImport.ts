import type { ApiWorkspace } from '@mesa/core/browser';
import { useState, useTransition } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import { type Preview, review } from './review';

export const limits = { files: 200, perFileMiB: 8, totalMiB: 32 };
const mib = 1024 * 1024;
const path = (file: File) => file.webkitRelativePath || file.name;

export function useImport(workspace: ApiWorkspace, draft?: Preview) {
  const call = useCall();
  const [pending, start] = useTransition();
  const [error, setError] = useState('');
  const [source, setSource] = useState<File[] | string>('');
  const files = typeof source === 'string' ? [] : source;
  const text = typeof source === 'string' ? source : '';
  const [preview, setPreview] = useState<Preview[] | undefined>(draft ? [draft] : undefined);
  const [progress, setProgress] = useState(0);

  const [skipped, setSkipped] = useState<string[]>([]);
  const [allowPartial, setAllowPartial] = useState(false);

  function choose(list: FileList | string) {
    setError('');
    if (typeof list === 'string') return setSource(list);
    if (!list.length) return;
    setSource('');
    if (list.length > limits.files)
      return setError(`Choose up to ${limits.files} files at a time.`);
    const batch = Array.from(list);
    const large = batch.find((file) => file.size > limits.perFileMiB * mib);
    if (large)
      return setError(`${path(large)} exceeds ${limits.perFileMiB} MiB. Choose smaller files.`);
    if (batch.reduce((sum, file) => sum + file.size, 0) > limits.totalMiB * mib)
      return setError(`Choose up to ${limits.totalMiB} MiB in total.`);
    setSource(batch);
  }

  function inspect(form: HTMLFormElement) {
    if (new Blob([text]).size > limits.perFileMiB * mib)
      return setError(`Paste a definition up to ${limits.perFileMiB} MiB.`);
    setError('');
    setProgress(1);
    start(async () => {
      const results: Preview[] = [];
      const decoder = new TextDecoder('utf-8', { fatal: true });
      for (const input of files.length ? files : [text]) {
        if (!form.isConnected) return;
        const label = typeof input === 'string' ? 'Pasted definition' : path(input);
        const file = files.length > 1 ? `${results.length + 1}. ${label}` : label;
        setProgress(results.length + 1);
        if (typeof input !== 'string' && !/\.(json|ya?ml)$/i.test(input.name)) {
          results.push({ file, error: 'Expected a JSON or YAML file.' });
          continue;
        }
        try {
          const definition =
            typeof input === 'string' ? input : decoder.decode(await input.arrayBuffer());
          if (!form.isConnected) return;
          const result = await call('api.import', definition);
          if (result.ok) {
            const data = result.data;
            const empty = !data.collections.length && !data.environments.length;
            results.push({ file, data, error: empty ? 'No definitions found.' : undefined });
          } else results.push({ file, error: result.error.message || 'Preview failed.' });
        } catch {
          results.push({ file, error: 'Could not read this file as UTF-8.' });
        }
      }
      setPreview(results);
    });
  }

  function back() {
    setPreview(undefined);
    setSkipped([]);
    setAllowPartial(false);
  }
  function toggle(id: string) {
    setSkipped((old) => (old.includes(id) ? old.filter((key) => key !== id) : [...old, id]));
  }

  const result = preview && review(preview, workspace, skipped);
  const disabled =
    pending ||
    (result
      ? (!result.draft.collections.length && !result.draft.environments.length) ||
        (result.failed > 0 && !allowPartial)
      : !files.length && !text.trim());
  const selection = { pending, files: files.map(path), text, choose };
  const summary = result && {
    ...result,
    allowPartial,
    setAllowPartial,
    toggle,
    all: !skipped.length ? 'copy' : skipped.length === result.conflicts.length ? 'skip' : 'mixed',
    setAll: (action: string) => setSkipped(action === 'copy' ? [] : result.conflicts),
    fileCount: draft ? 1 : files.length,
  };
  return { selection, summary, pending, error, progress, disabled, inspect, back };
}
export type ImportState = ReturnType<typeof useImport>;
