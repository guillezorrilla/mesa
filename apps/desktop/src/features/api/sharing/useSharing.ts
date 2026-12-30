import type { ApiCollection } from '@mesa/core/browser';
import { useState, useTransition } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import { useCopyText } from '@/lib/calls/useCopyText';
import type { DataOf } from '@/lib/client';
import type { Studio } from '../useStudio';
import type { locationFields } from './HandoffFields';

export function canShareTemplates(collection: ApiCollection, allowCapture = false) {
  return collection.requests.every(
    (r) =>
      !r.client &&
      !r.requiresScript &&
      !Object.entries(r.runnerHooks ?? {}).some(
        ([key, value]) => value && !(allowCapture && key === 'output' && !r.checks?.length),
      ),
  );
}

export function useSharing({ workspace, revision, workspaceDirty }: Studio) {
  const call = useCall();
  const copy = useCopyText();
  const [author, setAuthor] = useState('');
  const [includePaths, setIncludePaths] = useState(false);
  // Captures require an explicit selection. Postman export stays hook-free.
  const supported = new Set(
    workspace.collections.filter((c) => canShareTemplates(c, true)).map((c) => c.id),
  );
  const [selected, setSelected] = useState(() =>
    workspace.collections.filter((c) => canShareTemplates(c)).map((c) => c.id),
  );
  const [destination, setDestination] = useState<typeof locationFields>();
  const [preview, setPreview] = useState<DataOf<'api.share'>>();
  const [error, setError] = useState('');
  const [pending, start] = useTransition();
  const [created, setCreated] = useState(false);
  const disabled =
    pending ||
    !author.trim() ||
    workspaceDirty ||
    !selected.length ||
    (!!destination && (!destination.file.trim() || !destination.repository.trim()));

  function submit() {
    if (disabled || created) return;
    setError('');
    start(async () => {
      const result = await call('api.share', {
        workspace: workspace.id,
        revision,
        author: author.trim(),
        includePaths,
        collections: selected,
        reviewed: preview,
        destination: preview && destination,
      });
      if (!result.ok) return setError(result.error.message);
      if (!preview) setPreview(result.data);
      else if (destination) setCreated(true);
      else await copy(JSON.stringify(result.data), 'workspace handoff');
    });
  }

  return {
    author,
    setAuthor,
    includePaths,
    setIncludePaths,
    supported,
    selected,
    setSelected,
    destination,
    setDestination,
    created,
    pending,
    preview,
    error,
    submit,
    disabled,
    back: () => {
      setError('');
      setPreview(undefined);
      setCreated(false);
    },
  };
}
