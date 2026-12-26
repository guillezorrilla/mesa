import type { ShareRow } from '@mesa/core';
import { useEffect, useState } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import { shareError } from './shareWords';
import { previewOf } from './useSharePreview';

/**
 * A shared session's link, how many turns it has that the copy at the store does not, and updating
 * or stopping the share. With `off`, it may not be shared any more, so its new turns are not read.
 */
export function useMadeShare(props: {
  share: ShareRow;
  off?: string;
  onChanged: () => Promise<void>;
  onClose: () => void;
}) {
  const { share, off } = props;
  const call = useCall();
  const [link, setLink] = useState<string>();
  /** Turns the session has now that the copy at the store does not. */
  const [since, setSince] = useState<number>();
  const [doing, setDoing] = useState<'update' | 'stop'>();
  const [failure, setFailure] = useState<string>();
  useEffect(() => {
    let current = true;
    // The link has the share's key: it stays in this dialog.
    void call('share.link', { share: share.id }).then((result) => {
      if (!current) return;
      if (result.ok) setLink(result.data.url);
      else setFailure(shareError(result.error));
    });
    return () => {
      current = false;
    };
  }, [call, share.id]);
  useEffect(() => {
    if (off) return;
    let current = true;
    void call('share.updatePreview', { session: share.session }).then((result) => {
      const now = result.ok ? undefined : previewOf(result.error)?.allTurns;
      if (current && now !== undefined) setSince(Math.max(0, now - (share.allTurns ?? now)));
    });
    return () => {
      current = false;
    };
  }, [call, share, off]);
  const act = async (what: 'update' | 'stop') => {
    setDoing(what);
    setFailure(undefined);
    const done =
      what === 'update'
        ? await call('share.update', { session: share.session })
        : await call('share.remove', { share: share.id });
    if (!done.ok) setFailure(shareError(done.error));
    // A share the store no longer has is dropped by the CLI, so the list is read again either way.
    await props.onChanged();
    setDoing(undefined);
    if (done.ok && what === 'stop') props.onClose();
  };
  return { link, since, doing, failure, act };
}
