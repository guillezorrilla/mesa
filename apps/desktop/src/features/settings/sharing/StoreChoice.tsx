import { useState } from 'react';
import { Muted } from '@/components/Muted';
import { Label } from '@/components/ui/label';
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group';
import { useAct } from '@/lib/useAct';
import { useCommand, useRun } from '@/lib/useCommand';
import { useMatches } from '../useMatches';
import { useSettings } from '../useSettings';
import { BucketForm } from './BucketForm';

const CARD =
  'rounded-lg border bg-card/60 px-4 py-3 has-[[data-state=checked]]:border-state-waiting';

/** Mesa's store or the person's own bucket, which is chosen once it is set up. */
export function StoreChoice() {
  const { reload } = useSettings();
  const store = useCommand('share.store');
  const run = useRun();
  const { acting, act } = useAct();
  /** Your own bucket picked before it is set up: its form shows, and Save chooses it. */
  const [settingUp, setSettingUp] = useState(false);
  const matches = useMatches(
    "Store Mesa's store your own bucket S3 R2 Backblaze MinIO Google Cloud Storage access key CORS",
  );
  const ready = Boolean(store.data?.bucket && store.data.key);
  const use = (next: 'mesa' | 'own') =>
    act(async () => {
      if (!(await run('share.store.use', { store: next }))) return undefined;
      setSettingUp(false);
      await Promise.all([store.refreshEverywhere(), reload()]);
      return undefined;
    });
  const value = settingUp ? 'own' : store.data?.store;
  return (
    <div data-setting-row hidden={!matches}>
      <RadioGroup
        aria-label="Store"
        className="gap-2"
        value={value ?? ''}
        disabled={acting || !store.data}
        onValueChange={(next) => {
          if (next === 'own' && !ready) setSettingUp(true);
          else void use(next as 'mesa' | 'own');
        }}
      >
        <div className={CARD}>
          <div className="flex items-start gap-3">
            <RadioGroupItem id="store-mesa" value="mesa" className="mt-0.5" />
            <Label htmlFor="store-mesa" className="grid flex-1 gap-1 font-normal">
              Mesa's store
              <Muted size="xs">
                Nothing to set up. Shares are encrypted first, so Mesa cannot read them. Links last
                up to 30 days.
              </Muted>
            </Label>
          </div>
        </div>
        <div className={CARD}>
          <div className="flex items-start gap-3">
            <RadioGroupItem id="store-own" value="own" className="mt-0.5" />
            <Label htmlFor="store-own" className="grid flex-1 gap-1 font-normal">
              Your own bucket
              <Muted size="xs">
                AWS S3, Cloudflare R2, Backblaze B2, MinIO or Google Cloud Storage. You pay your
                provider for storage and for each download. Links last up to 7 days.
              </Muted>
            </Label>
          </div>
          {value === 'own' && store.data && (
            <BucketForm
              key={JSON.stringify(store.data.bucket)}
              store={store.data}
              onSaved={() => use('own')}
            />
          )}
        </div>
      </RadioGroup>
    </div>
  );
}
