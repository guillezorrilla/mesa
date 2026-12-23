import { CircleCheck } from 'lucide-react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { MoreOptions, OptionRow } from './MoreOptions';
import { StepFoot } from './StepFoot';
import type { BucketSetupState } from './useBucketSetup';
import { useNameCheck } from './useNameCheck';

/** The bucket's name, its place and the rest, filled in, so that Continue is enough. */
export function NameStep({ setup }: { setup: BucketSetupState }) {
  const { options, change, guide, make, provider, refusal } = setup;
  const checked = useNameCheck(setup);
  const where = guide?.places.length && (make === 'new' || provider === 'r2');
  // Back from the next step, a name that is taken may well be by this person's own new bucket.
  const mine = guide?.options.bucket === options.bucket.trim();
  const bad = checked?.state === 'wrong' || (checked?.state === 'taken' && !mine);
  const refused = refusal?.field === 'bucket' ? refusal.message : undefined;
  const label = guide?.label ?? 'the provider';
  const start = make === 'rule' || make === 'key';
  return (
    <form
      className="space-y-4"
      onSubmit={(event) => {
        event.preventDefault();
        if (!setup.busy) void setup.plan();
      }}
    >
      {start ? (
        <div className="divide-y rounded-lg border">
          {make === 'rule' ? (
            <OptionRow setup={setup} name="days" />
          ) : (
            <OptionRow setup={setup} name="key" />
          )}
        </div>
      ) : (
        <div className="grid grid-cols-2 gap-4">
          <div className="grid content-start gap-2">
            <Label htmlFor="bucket-name">{make === 'new' ? 'Name' : `Its name at ${label}`}</Label>
            <Input
              id="bucket-name"
              value={options.bucket}
              autoComplete="off"
              spellCheck={false}
              aria-invalid={bad || Boolean(refused)}
              aria-describedby="bucket-name-said"
              onChange={(event) => change({ bucket: event.target.value })}
            />
            <div id="bucket-name-said" aria-live="polite" className="min-h-4 text-xs">
              {refused ? (
                <p className="text-destructive">{refused}</p>
              ) : bad ? (
                <p className="text-destructive">
                  {checked.message}{' '}
                  {checked.suggestion && (
                    <>
                      Try{' '}
                      <button
                        type="button"
                        className="underline"
                        onClick={() => change({ bucket: checked.suggestion ?? '' })}
                      >
                        {checked.suggestion}
                      </button>
                      .
                    </>
                  )}
                </p>
              ) : (
                make === 'new' && (
                  <Muted size="xs" className="flex items-start gap-1.5">
                    {checked?.state === 'free' && (
                      <CircleCheck aria-hidden className="size-3.5 shrink-0 text-state-idle" />
                    )}
                    {(checked?.state !== 'taken' && checked?.message) || guide?.unique}
                  </Muted>
                )
              )}
            </div>
          </div>
          {where && (
            <div className="grid content-start gap-2">
              <Label htmlFor="bucket-place">Where it is kept</Label>
              <NativeSelect
                id="bucket-place"
                value={options.place}
                onChange={(event) => change({ place: event.target.value })}
              >
                {guide.places.map(({ id, name }, index) => (
                  <NativeSelectOption key={id} value={id}>
                    {index === 0 && guide.command ? `${name} (nearest)` : name}
                  </NativeSelectOption>
                ))}
              </NativeSelect>
            </div>
          )}
        </div>
      )}
      {make === 'have' && (
        <div className="flex items-start gap-3">
          <Checkbox
            id="bucket-clean"
            className="mt-0.5"
            checked={!setup.keepOld}
            onCheckedChange={(on) => setup.setKeepOld(on !== true)}
          />
          <Label htmlFor="bucket-clean" className="grid gap-1 font-normal">
            Delete old shares after {options.days} days
            <Muted size="xs">
              Only in the folder {options.folder}, which Mesa makes. Your other files stay.
            </Muted>
          </Label>
        </div>
      )}
      {!start && <MoreOptions setup={setup} />}
      {refusal && !refusal.field && <ErrorLine className="text-xs">{refusal.message}</ErrorLine>}
      <StepFoot
        onBack={start ? undefined : () => setup.go('which')}
        next="Continue"
        busy={setup.busy}
        disabled={bad || !options.bucket.trim()}
      />
    </form>
  );
}
