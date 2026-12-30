import type { ApiPair, ApiRequest } from '@mesa/core/browser';
import { useEffect, useState } from 'react';
import { useCall } from '@/lib/calls/useCommand';

// Avoid retaining drafts in the read cache. A stale preview must never be copyable.
export function useSnippet(
  request: ApiRequest,
  language: string,
  authorization?: Record<string, ApiPair>,
) {
  const call = useCall();
  const [result, set] = useState<{
    request: ApiRequest;
    language: string;
    authorization?: Record<string, ApiPair>;
    snippet?: string;
    notes?: string[];
    error?: string;
  }>();
  useEffect(() => {
    let current = true;
    const timer = setTimeout(() => {
      const draft = request.bodyDraft;
      const bodyDraft =
        draft && (draft.mode === 'binary' || draft.mode === 'form-data')
          ? {
              mode: draft.mode,
              format: draft.format,
              multipart:
                draft.mode === 'form-data'
                  ? draft.multipart
                      ?.filter((row) => row.enabled)
                      .map((row) => ({ ...row, value: '', description: '' }))
                  : undefined,
            }
          : undefined;
      const input = {
        ...request,
        bodyDraft,
        body: request.body ? '{{body}}' : '',
        params: undefined,
        headers: request.headers.filter((row) => row.enabled),
      };
      void call('api.snippet', { request: input, variables: [], language, authorization }).then(
        (reply) => {
          if (current)
            set({
              request,
              language,
              authorization,
              ...(reply.ok ? reply.data : { error: reply.error.message }),
            });
        },
      );
    }, 120);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [request, language, authorization, call]);
  return result?.request === request &&
    result.language === language &&
    result.authorization === authorization
    ? result
    : undefined;
}
