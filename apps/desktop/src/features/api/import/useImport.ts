import type { ApiWorkspace } from '@mesa/core/browser';
import { useState, useTransition } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import type { Preview } from './review';
import { usePlan } from './usePlan';

type Source = 'files' | 'paste' | 'migration';

export const limits = { files: 200, perFileMiB: 8, totalMiB: 32 };
function encoded(file: File) {
  return new Promise<string>((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result).split(',')[1] ?? '');
    reader.onerror = () => reject(Error('Could not read ZIP.'));
    reader.readAsDataURL(file);
  });
}

const mib = 1024 * 1024;
const path = (file: File) => file.webkitRelativePath || file.name;

export function useImport(workspace: ApiWorkspace, draft?: Preview) {
  const call = useCall();
  const [pending, start] = useTransition();
  const [error, setError] = useState('');
  const [mode, setMode] = useState<Source>('files');
  const [pasted, setPasted] = useState('');
  const [selected, setSelected] = useState<File[]>([]);
  const files = mode === 'paste' ? [] : selected;
  const text = mode === 'paste' ? pasted : '';
  const [preview, setPreview] = useState<Preview[] | undefined>(draft ? [draft] : undefined);
  const [progress, setProgress] = useState(0);

  const plan = usePlan(workspace, preview);
  const [allowPartial, setAllowPartial] = useState(false);

  function choose(list: FileList | string) {
    setError('');
    if (typeof list === 'string') return setPasted(list);
    if (!list.length) return;
    setSelected([]);
    if (list.length > limits.files)
      return setError(`Choose up to ${limits.files} files at a time.`);
    const batch = Array.from(list);
    if (batch.length > 1 && batch.some((file) => /\.zip$/i.test(file.name)))
      return setError('Choose one ZIP at a time, separately from other files.');
    const large = batch.find((file) => file.size > limits.perFileMiB * mib);
    if (large)
      return setError(`${path(large)} exceeds ${limits.perFileMiB} MiB. Choose smaller files.`);
    if (batch.reduce((sum, file) => sum + file.size, 0) > limits.totalMiB * mib)
      return setError(`Choose up to ${limits.totalMiB} MiB in total.`);
    setSelected(batch);
  }

  function inspect(form: HTMLFormElement) {
    if (new Blob([text]).size > limits.perFileMiB * mib)
      return setError(`Paste a definition up to ${limits.perFileMiB} MiB.`);
    setError('');
    setProgress(1);
    start(async () => {
      const results: Preview[] = [];
      const archive = files[0];
      if (archive && /\.zip$/i.test(archive.name)) {
        try {
          const bytes = await encoded(archive);
          if (!form.isConnected) return;
          const result = await call('api.archive', bytes);
          if (!result.ok) return setError(result.error.message);
          setPreview(result.data);
        } catch {
          setError('Could not read ZIP.');
        }
        return;
      }
      const decoder = new TextDecoder('utf-8', { fatal: true });
      for (const input of files.length ? files : [text]) {
        if (!form.isConnected) return;
        const label = typeof input === 'string' ? 'Pasted definition' : path(input);
        const file = files.length > 1 ? `${results.length + 1}. ${label}` : label;
        setProgress(results.length + 1);
        if (typeof input !== 'string' && !/\.(json|ya?ml|curl)$/i.test(input.name)) {
          results.push({ file, error: 'Expected a JSON, YAML or cURL file.' });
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
    plan.reset();
    setError('');
    setAllowPartial(false);
  }
  const result = plan.summary;
  const disabled =
    pending ||
    plan.pending ||
    !!plan.error ||
    (result
      ? (!result.draft.collections.length && !result.draft.environments.length) ||
        (result.failed > 0 && !allowPartial)
      : !files.length && !text.trim());
  const selection = {
    pending,
    files: files.map(path),
    text,
    choose,
    mode,
    dirty: !!pasted,
    clear: () => setSelected([]),
    switchSource: (next: Source) => {
      if (pending) return;
      setError('');
      setMode(next);
    },
  };
  const summary = result && {
    ...result,
    allowPartial,
    setAllowPartial,
    pick: plan.pick,
    setAll: plan.setAll,
    planning: plan.pending,
    fileCount: draft || files.length ? result.groups.length : 0,
  };
  return {
    resetChoices: () => {
      plan.reset();
      setAllowPartial(false);
    },
    selection,
    summary,
    pending,
    planning: plan.pending,
    error: error || plan.error,
    progress,
    disabled,
    inspect,
    back,
    preview,
    retry: plan.retry,
  };
}
export type ImportState = ReturnType<typeof useImport>;
