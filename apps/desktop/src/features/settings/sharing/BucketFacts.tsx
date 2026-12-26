import type { ShareStore, ShareStoreTest } from '@mesa/core';
import { type ReactNode, useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useAct } from '@/lib/calls/useAct';
import { useCall } from '@/lib/calls/useCommand';
import { BucketChecks } from './BucketChecks';
import type { Start } from './setup/useBucketSetup';

/** The bucket as it was set up, what can still be changed, and a check of it. */
export function BucketFacts(props: { store: ShareStore; onSetUp: (start: Start) => void }) {
  const { bucket, setup, key } = props.store;
  const call = useCall();
  const { acting: checking, act } = useAct();
  const [tested, setTested] = useState<ShareStoreTest>();
  const [failure, setFailure] = useState<string>();
  if (!bucket) return null;
  const folder = bucket.prefix.replace(/\/$/, '');
  const provider = setup?.provider ?? undefined;
  const again = (make: 'rule' | 'key') =>
    props.onSetUp({
      provider,
      choice: {
        make,
        bucket: bucket.bucket,
        folder,
        days: String(setup?.days ?? 8),
        ...(setup?.key ? { key: setup.key } : {}),
        ...(provider === 'r2' && setup?.place ? { place: setup.place } : {}),
      },
    });
  const check = () =>
    act(async () => {
      setFailure(undefined);
      const done = await call('share.store.test');
      if (done.ok) setTested(done.data);
      else setFailure(done.error.message);
      return undefined;
    });
  const works = tested && (tested.passed ? ', works' : ', see below');
  const change = (label: string, name: string, make: 'rule' | 'key') =>
    provider && (
      <Button size="sm" variant="ghost" aria-label={name} onClick={() => again(make)}>
        {label}
      </Button>
    );
  const rows: readonly (readonly [string, ReactNode, ReactNode?])[] = [
    ['Bucket', setup?.label ? `${bucket.bucket}, at ${setup.label}` : bucket.bucket],
    setup?.placeName ? ['Where it is kept', setup.placeName] : ['Address', bucket.endpoint],
    [
      'Old files are deleted',
      setup?.days ? `After ${setup.days} days` : 'Not by a rule of Mesa',
      change('Change', 'Change when old files are deleted', 'rule'),
    ],
    ['Folder', folder],
    [
      'Key',
      key ? `${setup?.key ?? 'In the Keychain'}${works ?? ''}` : 'Missing',
      change('Replace', 'Replace the key', 'key'),
    ],
  ];
  return (
    <div className="mt-3 ml-7 text-sm" data-testid="bucket-facts">
      <dl className="divide-y border-y">
        {rows.map(([name, value, action]) => (
          <div key={name} className="grid min-h-10 grid-cols-[10rem_1fr_auto] items-center gap-2">
            <dt className="text-muted-foreground">{name}</dt>
            <dd className="min-w-0 break-words">{value}</dd>
            {action}
          </div>
        ))}
      </dl>
      <div className="flex items-center gap-2 pt-3">
        <Muted size="xs" className="mr-auto">
          To change the name, the place or the folder, set it up again.
        </Muted>
        <Button
          size="sm"
          variant="outline"
          data-testid="bucket-test"
          disabled={checking || !key}
          onClick={() => void check()}
        >
          {checking ? 'Checking...' : 'Check it'}
        </Button>
        <Button size="sm" variant="outline" disabled={checking} onClick={() => props.onSetUp({})}>
          Set up again
        </Button>
      </div>
      {failure && <ErrorLine className="pt-3">{failure}</ErrorLine>}
      {tested && (
        <div className="pt-3">
          <BucketChecks tested={tested} />
        </div>
      )}
    </div>
  );
}
