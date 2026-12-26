import type { ShareStore } from '@mesa/core';
import { ArrowLeft } from 'lucide-react';
import { use, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { Working } from '@/components/status/Working';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import { useTypedGuard } from '@/lib/window/useTypedGuard';
import { SettingsContext } from '../../useSettings';
import { BucketForm } from '../BucketForm';
import { BucketSteps } from './BucketSteps';
import { type Start, useBucketSetup } from './useBucketSetup';

/** Your own bucket, set up in the place of the Sharing page until it works or the person leaves. */
export function BucketSetup(props: { start: Start; onClose: () => void }) {
  const reload = use(SettingsContext)?.reload;
  const store = useCommand('share.store');
  const run = useRun();
  const setup = useBucketSetup(props.start);
  const finish = async () => {
    await Promise.all([store.refreshEverywhere(), reload?.()]);
    props.onClose();
  };
  const [typed, setTyped] = useState(false);
  const started = typed || setup.been('make');
  const guard = useTypedGuard(() => started);
  const { theirs } = props.start;
  const other = (
    <OtherStore
      store={store.data}
      keyOnly={theirs}
      onSaved={async () => {
        // The company may have chosen it, and then nobody sets it.
        const chosen = store.data?.store === 'own';
        if (chosen || (await run('share.store.use', { store: 'own' }))) await finish();
      }}
    />
  );
  return (
    <div
      data-setting-row
      className="space-y-4"
      data-testid="bucket-setup"
      // The window around it stays on Escape, and asks before it drops what was started.
      data-setup={setup.step === 'done' ? undefined : started ? 'started' : ''}
      onInput={({ target }) =>
        target instanceof HTMLInputElement && target.type !== 'radio' && setTyped(true)
      }
    >
      {guard.ask}
      <div className="flex items-center gap-1">
        <IconButton
          label="Back to Sharing"
          icon={ArrowLeft}
          className="-ml-2"
          onClick={() => (setup.step === 'done' ? void finish() : guard.leave(props.onClose))}
        />
        <h2 className="text-lg font-semibold">{theirs ? 'Your key' : 'Your own bucket'}</h2>
      </div>
      {theirs && setup.provider === 'other' ? (
        <>
          <h3 className="text-sm font-medium">The key you were given</h3>
          {other}
        </>
      ) : (
        <BucketSteps setup={setup} other={other} onDone={() => void finish()} />
      )}
    </div>
  );
}

function OtherStore(props: {
  store?: ShareStore;
  keyOnly?: boolean;
  onSaved: () => Promise<void>;
}) {
  if (!props.store) return <Working>Reading your store.</Working>;
  return <BucketForm store={props.store} keyOnly={props.keyOnly} onSaved={props.onSaved} />;
}
