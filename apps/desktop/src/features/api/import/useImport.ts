import type { ApiWorkspace } from '@mesa/core/browser';
import { useState, useTransition } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import type { SessionDraft } from '../sessionDraft';
import type { locationFields } from '../sharing/HandoffFields';
import { type Preview, review } from './review';

export const limits = { files: 200, perFileMiB: 8, totalMiB: 32 };
const mib = 1024 * 1024;
const path = (file: File) => file.webkitRelativePath || file.name;

export function useImport(workspace: ApiWorkspace, revision: number, draft?: SessionDraft) {
  const call = useCall();
  const [pending, start] = useTransition();
  const [error, setError] = useState('');
  const [git, setGit] = useState<typeof locationFields>();
  const [target, setTarget] = useState('');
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
      if (git) {
        const result = await call('api.handoff', { ...git, target: target || undefined });
        if (!result.ok) return setError(result.error.message);
        const { draft, snapshot, target: commit } = result.data;
        setPreview([
          {
            file: `${git.repository}/${git.file} at ${commit ?? 'working tree'}`,
            data: draft,
            snapshot,
          },
        ]);
        return;
      }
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
      setPreview(results);
    });
  }

  function apply(form: HTMLFormElement, accept: () => void) {
    if (!preview?.some((p) => p.data?.handoff)) return accept();
    setError('');
    start(async () => {
      const changed = 'The source changed. Reopen it and review the latest definitions.';
      if (git) {
        const result = await call('api.handoff', {
          ...git,
          target: target || undefined,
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
            if (
              new TextDecoder('utf-8', { fatal: true }).decode(await file.arrayBuffer()) !== prior
            )
              return setError(changed);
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

  function back() {
    setError('');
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
      : git
        ? !git.repository.trim() || !git.file.trim()
        : !files.length && !text.trim());
  const selection = {
    pending,
    files: files.map(path),
    text,
    choose,
    git,
    setGit,
    target,
    setTarget,
  };
  const skippedConflicts = result?.conflicts.filter((id) => skipped.includes(id)).length;
  const summary = result && {
    ...result,
    allowPartial,
    setAllowPartial,
    toggle,
    all: !skippedConflicts
      ? 'copy'
      : skippedConflicts === result.conflicts.length
        ? 'skip'
        : 'mixed',
    setAll: (action: string) =>
      setSkipped([
        ...skipped.filter((id) => !result.conflicts.includes(id)),
        ...(action === 'copy' ? [] : result.conflicts),
      ]),
    fileCount: draft || git ? 1 : files.length,
  };
  return { selection, summary, pending, error, progress, disabled, inspect, back, apply };
}
export type ImportState = ReturnType<typeof useImport>;
