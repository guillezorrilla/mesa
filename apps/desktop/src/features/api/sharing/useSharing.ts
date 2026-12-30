import { useState, useTransition } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import { useCopyText } from '@/lib/calls/useCopyText';
import type { Studio } from '../useStudio';

export function useSharing({ workspace, revision, workspaceDirty }: Studio) {
  const call = useCall();
  const copy = useCopyText();
  const [author, setAuthor] = useState('');
  const [includePaths, setIncludePaths] = useState(false);
  const [preview, setPreview] = useState('');
  const [error, setError] = useState('');
  const [pending, start] = useTransition();

  function submit() {
    if (preview) {
      void copy(preview, 'workspace handoff');
      return;
    }
    start(async () => {
      const result = await call('api.share', {
        workspace: workspace.id,
        revision,
        author: author.trim(),
        includePaths,
      });
      if (!result.ok) return setError(result.error.message);
      setError('');
      setPreview(JSON.stringify(result.data, null, 2));
    });
  }

  return {
    author,
    setAuthor,
    includePaths,
    setIncludePaths,
    pending,
    preview,
    error,
    submit,
    disabled: pending || !author.trim() || workspaceDirty || !workspace.collections.length,
    back: () => setPreview(''),
  };
}
