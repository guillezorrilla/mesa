import type { ShareStore } from '@mesa/core';
import { ArrowLeft } from 'lucide-react';
import { useContext, useRef } from 'react';
import { IconButton } from '@/components/IconButton';
import { useCommand, useRun } from '@/lib/useCommand';
import { SettingsContext } from '../../useSettings';
import { BucketForm } from '../BucketForm';
import { BucketBar, BucketSteps } from './BucketSteps';
import { type Start, useBucketSetup } from './useBucketSetup';

/** Your own bucket, set up in the place of the Sharing page until it works or the person leaves. */
export function BucketSetup(props: { start: Start; onClose: () => void }) {
  const reload = useContext(SettingsContext)?.reload;
  const store = useCommand('share.store');
  const run = useRun();
  const setup = useBucketSetup(props.start);
  const before = useRef(store.data?.store);
  before.current ??= store.data?.store;
  const finish = async () => {
    // A company's storage is only tried here: this person's own shares go where they went.
    if (props.start.company && before.current === 'mesa')
      await run('share.store.use', { store: 'mesa' });
    await Promise.all([store.refreshEverywhere(), reload?.()]);
    props.onClose();
  };
  const { theirs } = props.start;
  const other = setup.provider === 'other' && (theirs || setup.step === 'which');
  return (
    <div data-setting-row className="space-y-4" data-testid="bucket-setup">
      <div className="flex items-center gap-1">
        <IconButton
          label={props.start.company ? 'Back' : 'Back to Sharing'}
          icon={ArrowLeft}
          className="-ml-2"
          onClick={() => (setup.step === 'done' ? void finish() : props.onClose())}
        />
        <h2 className="text-lg font-medium">
          {theirs ? 'Your key' : props.start.company ? "Your company's bucket" : 'Your own bucket'}
        </h2>
      </div>
      {other ? (
        <OtherStore
          store={store.data}
          keyOnly={theirs}
          onSaved={async () => {
            // The company may have chosen it, and then nobody sets it.
            const chosen = store.data?.store === 'own';
            if (chosen || (await run('share.store.use', { store: 'own' }))) await finish();
          }}
        />
      ) : (
        <>
          {!theirs && <BucketBar step={setup.step} />}
          <BucketSteps setup={setup} onDone={() => void finish()} />
        </>
      )}
    </div>
  );
}

function OtherStore(props: {
  store?: ShareStore;
  keyOnly?: boolean;
  onSaved: () => Promise<void>;
}) {
  if (!props.store) return null;
  return (
    <>
      <h3 className="text-base font-medium">
        {props.keyOnly ? 'The key you were given' : 'The values of your store'}
      </h3>
      <BucketForm store={props.store} keyOnly={props.keyOnly} onSaved={props.onSaved} />
    </>
  );
}
