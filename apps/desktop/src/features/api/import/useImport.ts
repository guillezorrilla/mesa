import type { ApiWorkspace } from '@mesa/core/browser';
import { useState, useTransition } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import type { SessionDraft } from '../sessionDraft';
import type { locationFields } from '../sharing/HandoffFields';
import { inventoryFiles, type Preview } from './inventory';
import { protectBatch } from './review';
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
export function useImport(
  workspace: ApiWorkspace,
  revision: number,
  draft: SessionDraft | undefined,
  workspaces: ApiWorkspace[],
  initialText = '',
) {
  const call = useCall();
  const [pending, start] = useTransition();
  const [error, setError] = useState('');
  const [git, setGit] = useState<typeof locationFields>();
  const [target, setTarget] = useState('');
  const [base, setBase] = useState('');
  const [mode, setMode] = useState<Source>(initialText ? 'paste' : 'files');
  const [pasted, setPasted] = useState(initialText);
  const [selected, setSelected] = useState<{ id: number; file: File }[]>([]);
  const visible = mode === 'paste' ? [] : selected;
  const files = visible.map(({ file }) => file);
  const text = mode === 'paste' ? pasted : '';
  const [preview, setPreview] = useState<Preview[] | undefined>(draft ? [draft] : undefined);
  const [progress, setProgress] = useState(0);

  const plan = usePlan(workspace, preview, workspaces);
  const [allowPartial, setAllowPartial] = useState(false);

  function choose(list: FileList | string) {
    setError('');
    if (typeof list === 'string') return setPasted(list);
    if (!list.length) return;
    if (files.length + list.length > limits.files)
      return setError(`Choose up to ${limits.files} files at a time.`);
    const batch = [...files, ...Array.from(list)];
    if (batch.length > 1 && batch.some((file) => /\.zip$/i.test(file.name)))
      return setError('Choose one ZIP at a time, separately from other files.');
    const large = batch.find((file) => file.size > limits.perFileMiB * mib);
    if (large)
      return setError(`${path(large)} exceeds ${limits.perFileMiB} MiB. Choose smaller files.`);
    if (batch.reduce((sum, file) => sum + file.size, 0) > limits.totalMiB * mib)
      return setError(`Choose up to ${limits.totalMiB} MiB in total.`);
    const startId = (selected.at(-1)?.id ?? 0) + 1;
    setSelected([...selected, ...Array.from(list, (file, i) => ({ id: startId + i, file }))]);
  }

  function inspect(form: HTMLFormElement) {
    if (new Blob([text]).size > limits.perFileMiB * mib)
      return setError(`Paste a definition up to ${limits.perFileMiB} MiB.`);
    setError('');
    setProgress(1);
    start(async () => {
      if (git) {
        const result = await call('api.handoff', {
          ...git,
          target: target || undefined,
          base: base || undefined,
        });
        if (!result.ok) return setError(result.error.message);
        const { draft, snapshot, target: commit, base: prior } = result.data;
        setPreview([
          {
            file: `${git.repository}/${git.file} at ${commit ?? 'working tree'}`,
            data: draft,
            snapshot,
            base: prior?.collections,
          },
        ]);
        return;
      }
      const results: Preview[] = [];
      const archive = files[0];
      if (archive && /\.zip$/i.test(archive.name)) {
        try {
          const bytes = await encoded(archive);
          if (!form.isConnected) return;
          const result = await call('api.archive', bytes);
          if (!result.ok) return setError(result.error.message);
          const entries = inventoryFiles(result.data);
          const handoff = entries.some((p) => p.data?.handoff);
          setPreview(
            entries.map((entry, index) => ({
              ...entry,
              definition: handoff && index === 0 ? bytes : undefined,
            })),
          );
        } catch {
          setError('Could not read ZIP.');
        }
        return;
      }
      const decoder = new TextDecoder('utf-8', { fatal: true });
      for (const input of files.length ? files : [text]) {
        if (!form.isConnected) return;
        const file = typeof input === 'string' ? 'Pasted definition' : path(input);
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
            const empty =
              !data.collections.length &&
              !data.environments.length &&
              data.sourceKind !== 'Workspace';
            results.push({
              file,
              data,
              definition: data.handoff ? definition : undefined,
              error: empty ? 'No definitions found.' : undefined,
            });
          } else results.push({ file, error: result.error.message || 'Preview failed.' });
        } catch {
          results.push({ file, error: 'Could not read this file as UTF-8.' });
        }
      }
      if (results.length > 1 && results.some(({ data }) => data?.references?.length)) {
        if (!form.isConnected) return;
        const result = await call(
          'api.reconcile',
          results.map(({ data }) => ({
            sourceKind: data?.sourceKind,
            postmanId:
              data?.workspaceId ??
              data?.collections[0]?.postmanId ??
              data?.environments[0]?.postmanId,
            references: data?.references,
          })),
        );
        if (!result.ok) return setError(result.error.message);
        for (const [i, { data }] of results.entries()) {
          if (!data?.references) continue;
          const resolved = result.data[i];
          if (resolved?.length !== data.references.length)
            return setError('Incomplete inventory. Preview again.');
          data.references = resolved;
        }
      }
      setPreview(inventoryFiles(protectBatch(results)));
    });
  }

  function apply(form: HTMLFormElement, commit: () => boolean) {
    function accept() {
      if (!commit())
        setError('The destination changed. Review the updated import before adding drafts.');
    }
    if (!preview?.some((p) => p.data?.handoff)) return accept();
    setError('');
    start(async () => {
      const changed = 'The source changed. Reopen it and review the latest definitions.';
      if (git) {
        const result = await call('api.handoff', {
          ...git,
          target: target || undefined,
          base: base || undefined,
          snapshot: preview[0]?.snapshot,
        });
        if (!result.ok) return setError(result.error.message);
      } else if (draft?.fileRevision) {
        const result = await call('files.look', {
          project: draft.project,
          checkout: draft.checkout,
          path: draft.file,
          known: draft.fileRevision,
        });
        if (!result.ok || !result.data.unchanged) return setError(changed);
      } else {
        for (const [index, file] of files.entries()) {
          const prior = preview[index]?.definition;
          if (!prior) continue;
          try {
            const current = /\.zip$/i.test(file.name)
              ? await encoded(file)
              : new TextDecoder('utf-8', { fatal: true }).decode(await file.arrayBuffer());
            if (current !== prior) return setError(changed);
          } catch {
            return setError(changed);
          }
        }
      }
      const latest = await call('api.list');
      if (!latest.ok) return setError(latest.error.message);
      if (latest.data.revision !== revision)
        return setError(
          'The destination changed. Keep your drafts and review the latest library before importing.',
        );
      if (form.isConnected) accept();
    });
  }

  function resetChoices() {
    plan.reset();
    setError('');
    setAllowPartial(false);
  }
  const summaries = plan.summaries?.map((summary) => ({
    ...summary,
    allowPartial,
    setAllowPartial,
    planning: pending || plan.pending,
    fileCount: draft || git || files.length ? summary.groups.length : 0,
  }));
  const disabled =
    pending ||
    plan.pending ||
    !!plan.error ||
    (preview
      ? !summaries?.some(({ draft }) => draft.collections.length || draft.environments.length) ||
        (!allowPartial && summaries.some(({ failed }) => failed > 0))
      : git
        ? !git.repository.trim() || !git.file.trim()
        : !files.length && !text.trim());
  const selection = {
    pending,
    files: visible.map(({ id, file }) => ({ id, name: path(file), bytes: file.size })),
    text,
    choose,
    git,
    setGit,
    target,
    setTarget,
    base,
    setBase,
    mode,
    dirty: !!pasted && pasted !== initialText,
    remove: (id: number) => {
      setError('');
      setSelected(selected.filter((entry) => entry.id !== id));
    },
    switchSource: (next: Source) => {
      if (pending) return;
      setError('');
      setMode(next);
    },
  };
  return {
    resetChoices,
    destinationFor: plan.destinationFor,
    assign: (indices: number[], workspaceId: string) => {
      if (pending) return;
      setError('');
      setAllowPartial(false);
      plan.assign(indices, workspaceId);
    },
    selection,
    summaries,
    pending,
    planning: plan.pending,
    error: error || plan.error,
    progress,
    disabled,
    inspect,
    apply,
    back: () => {
      setPreview(undefined);
      resetChoices();
    },
    preview,
    retry: plan.retry,
  };
}
export type ImportState = ReturnType<typeof useImport>;
