import type { SharePreview } from '@mesa/core';
import { useEffect, useState } from 'react';
import { type CommandError, useCall } from '@/lib/calls/useCommand';
import type { ShareChoice } from '@/lib/client/sessions/share';

/** The preview a refused share carries, when a yes is all it lacks. */
export function previewOf(error: CommandError): SharePreview | undefined {
  const details = error.details as SharePreview | undefined;
  return details?.reason === 'not_agreed' ? details : undefined;
}

/**
 * What would leave this Mac with `choice`, sealed and counted by the CLI; the last answer stays
 * while a new choice is counted.
 */
export function useSharePreview(choice: ShareChoice) {
  const call = useCall();
  const key = JSON.stringify(choice);
  const [revision, setRevision] = useState(0);
  const [read, setRead] = useState<{
    revision: number;
    key: string;
    preview?: SharePreview;
    error?: CommandError;
  }>();
  useEffect(() => {
    let current = true;
    void call('share.preview', JSON.parse(key) as ShareChoice).then((result) => {
      if (!current || result.ok) return;
      const preview = previewOf(result.error);
      setRead(preview ? { revision, key, preview } : { revision, key, error: result.error });
    });
    return () => {
      current = false;
    };
  }, [call, key, revision]);
  return {
    preview: read?.preview,
    error: read?.error,
    counting: read?.key !== key || read.revision !== revision,
    refresh: () => setRevision((n) => n + 1),
  };
}
