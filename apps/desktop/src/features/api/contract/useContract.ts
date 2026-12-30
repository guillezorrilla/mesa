import type { ApiCollection, ApiContractInput, ApiContractReview } from '@mesa/core/browser';
import { useState, useTransition } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import type { Studio } from '../useStudio';

export type ContractProps = {
  collection?: ApiCollection;
  add: Studio['add'];
  edit: Studio['edit'];
  close: () => void;
};

export function useContract({ collection, add, edit, close }: ContractProps) {
  const call = useCall();
  const [pending, start] = useTransition();
  const [error, setError] = useState('');
  const [source, setSource] = useState({
    repository: '',
    spec: 'openapi.yaml',
    base: 'HEAD',
    target: '',
  });
  const [review, setReview] = useState<ApiContractReview>();
  const [tab, setTab] = useState<'changes' | 'requests' | 'sdk' | 'docs'>('changes');

  function back() {
    setError('');
    setReview(undefined);
    setTab('changes');
  }

  function run(action: ApiContractInput['action']) {
    if (pending) return;
    setError('');
    start(async () => {
      const result = await call('api.contract', {
        ...source,
        target: source.target || undefined,
        collection: collection?.requests.map(({ method, url }) => ({ method, url })),
        action,
        snapshot: action === 'review' ? undefined : review?.snapshot,
      });
      if (!result.ok) {
        back();
        setError(result.error.message);
        return;
      }
      if (result.data.draft) {
        if (action === 'append' && collection) {
          edit({
            ...collection,
            requests: [...collection.requests, ...result.data.draft.requests],
          });
        } else add({ collections: [result.data.draft], environments: [] });
        close();
      } else setReview(result.data);
    });
  }
  return { pending, error, source, setSource, review, tab, setTab, back, run };
}
