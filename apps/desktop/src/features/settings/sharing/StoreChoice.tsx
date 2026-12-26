import { CHOICE_CARD } from '@/components/controls/ChoiceCards';
import { Muted } from '@/components/text/Muted';
import { Label } from '@/components/ui/label';
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group';
import { useAct } from '@/lib/calls/useAct';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import { useMatches } from '../useMatches';
import { useSettings } from '../useSettings';
import { BucketFacts } from './BucketFacts';
import type { Start } from './setup/useBucketSetup';

const CARD = `${CHOICE_CARD} py-3`;

/** Mesa's store or the person's own bucket; one that is not set up yet opens its steps. */
export function StoreChoice(props: { onSetUp: (start: Start) => void }) {
  const { reload } = useSettings();
  const store = useCommand('share.store');
  const run = useRun();
  const { acting, act } = useAct();
  const matches = useMatches(
    "Store Mesa's store your own bucket S3 R2 Backblaze MinIO Google Cloud Storage access key CORS",
  );
  const ready = Boolean(store.data?.bucket && store.data.key);
  const use = (next: 'mesa' | 'own') =>
    act(async () => {
      if (!(await run('share.store.use', { store: next }))) return undefined;
      await Promise.all([store.refreshEverywhere(), reload()]);
      return undefined;
    });
  return (
    <div data-setting-row hidden={!matches} className="p-3">
      <RadioGroup
        aria-label="Store"
        className="gap-2"
        value={store.data?.store ?? ''}
        disabled={acting || !store.data}
        onValueChange={(next) => {
          if (next === 'own' && !ready) props.onSetUp({});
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
          {store.data?.store === 'own' && (
            <BucketFacts store={store.data} onSetUp={props.onSetUp} />
          )}
        </div>
      </RadioGroup>
    </div>
  );
}
