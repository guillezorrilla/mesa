import type { ApiCollection, ApiContractInput, ApiContractReview } from '@mesa/core/browser';
import { useState, useTransition } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import type { Studio } from '../useStudio';

export type ContractProps = {
  collection?: ApiCollection;
  revision: number;
  add: Studio['add'];
  edit: Studio['edit'];
  close: () => void;
};

export function useContract({ collection, revision, add, edit, close }: ContractProps) {
  const call = useCall();
  const [pending, start] = useTransition();
  const [error, setError] = useState('');
  const [source, setSource] = useState({
    repository: '',
    spec: 'openapi.yaml',
    base: 'HEAD',
    target: '',
  });
  const [selected, setSelected] = useState<string[]>([]);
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
        collection: collection?.requests
          .filter((r) => !r.client)
          .map(({ method, url }) => ({ method, url })),
        action,
        selected: action === 'append' ? selected : undefined,
        snapshot: action === 'review' ? undefined : review?.snapshot,
      });
      if (!result.ok) {
        back();
        setError(result.error.message);
        return;
      }
      if (result.data.draft) {
        const saved = await call('api.list');
        if (!saved.ok) return setError(saved.error.message);
        if (saved.data.revision !== revision)
          return setError('The library changed. Reopen this review against the latest workspace.');
        if (action === 'append' && collection) {
          edit({
            ...collection,
            requests: [...collection.requests, ...result.data.draft.requests],
          });
        } else add({ collections: [result.data.draft], environments: [] });
        close();
      } else {
        if (result.data.snapshot !== review?.snapshot)
          setSelected(result.data.comparison?.missing ?? []);
        setReview(result.data);
      }
    });
  }
  return {
    selected,
    setSelected,
    pending,
    error,
    source,
    setSource,
    review,
    tab,
    setTab,
    back,
    run,
  };
}
