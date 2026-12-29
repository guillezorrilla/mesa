import type { SharePreview, ShareRow } from '@mesa/core';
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
  const [preview, setPreview] = useState<SharePreview>();
  const since = preview && Math.max(0, preview.allTurns - (share.allTurns ?? preview.allTurns));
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
      if (!current || result.ok) return;
      const next = previewOf(result.error);
      setPreview(next);
      if (!next) setFailure(shareError(result.error));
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
        ? await call('share.update', { session: share.session, expect: preview?.expect })
        : await call('share.remove', { share: share.id });
    if (!done.ok) setFailure(shareError(done.error));
    // A share the store no longer has is dropped by the CLI, so the list is read again either way.
    await props.onChanged();
    setDoing(undefined);
    if (done.ok && what === 'stop') props.onClose();
  };
  return { link, since, preview, doing, failure, act };
}
