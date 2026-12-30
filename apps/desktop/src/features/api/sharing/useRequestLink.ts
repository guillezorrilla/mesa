import type { ApiRequest } from '@mesa/core/browser';
import { useState, useTransition } from 'react';
import { type CommandError, useCall } from '@/lib/calls/useCommand';
import { useCopyText } from '@/lib/calls/useCopyText';
import type { CallArgs, DataOf } from '@/lib/client';

type Review = {
  draft: CallArgs<'share.requestPreview'>[0];
  preview: DataOf<'share.requestPreview'>;
  published?: { id: string; expiresAt: string };
};

export function useRequestLink(request: ApiRequest, project?: string) {
  const call = useCall();
  const copy = useCopyText();
  const [review, setReview] = useState<Review>();
  const [mode, setMode] = useState<'share' | 'copy' | 'revoke'>();
  const [error, setError] = useState('');
  const [pending, start] = useTransition();
  const stale = review && (review.draft.request !== request || review.draft.project !== project);
  const published = review?.published;

  function linkFailure(reason: CommandError) {
    if (reason.code === 'not_found') {
      setReview(undefined);
      setMode('share');
      setError('This link is no longer available. Review the draft to create another one.');
    } else setError(reason.message);
  }

  function close() {
    if (pending) return;
    if (!published) setReview(undefined);
    setMode(undefined);
    setError('');
  }

  function open(action: 'share' | 'copy', refresh = false) {
    if (pending) return;
    setError('');
    setMode(action);
    if (!refresh && published && Date.parse(published.expiresAt) > Date.now()) {
      if (action === 'copy' && !stale) copyLink();
      return;
    }
    preview(false);
  }

  function preview(includePaths: boolean) {
    if (pending) return;
    setReview(undefined);
    setError('');
    const draft = { request, project, includePaths };
    start(async () => {
      const result = await call('share.requestPreview', draft);
      if (!result.ok) return setError(result.error.message);
      setReview({ draft, preview: result.data });
    });
  }

  function copyLink() {
    if (!published || stale) return;
    setError('');
    start(async () => {
      const result = await call('share.link', { share: published.id });
      if (!result.ok) return linkFailure(result.error);
      await copy(result.data.url, 'request link');
    });
  }

  function submit() {
    if (pending || !mode) return;
    if (mode !== 'revoke' && (!review || stale)) return open(mode, true);
    if (!review) return;
    if (published && mode !== 'revoke') return open('copy');
    setError('');
    start(async () => {
      if (published) {
        const result = await call('share.remove', { share: published.id });
        if (!result.ok) return linkFailure(result.error);
        setReview(undefined);
        setMode(undefined);
        return;
      }
      const result = await call('share.requestPublish', {
        ...review.draft,
        expect: review.preview.expect,
      });
      if (!result.ok) {
        setReview(undefined);
        return setError(result.error.message);
      }
      const { id, expiresAt, link } = result.data;
      setReview({ ...review, published: { id, expiresAt } });
      if (mode === 'copy') await copy(link, 'request link');
    });
  }

  return {
    mode,
    preview: review?.preview,
    includePaths: review?.draft.includePaths ?? false,
    setIncludePaths: preview,
    published,
    stale,
    pending,
    error,
    open,
    submit,
    close,
    confirmRevoke: () => {
      setError('');
      setMode('revoke');
    },
  };
}
