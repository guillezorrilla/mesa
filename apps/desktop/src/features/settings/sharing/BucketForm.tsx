import type { ShareStore, ShareStoreTest } from '@mesa/core';
import { LockKeyhole } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { useCall } from '@/lib/useCommand';
import { BucketChecks } from './BucketChecks';
import { PROVIDERS, type Provider, providerOf } from './providers';

const KEPT = 'Kept in the Keychain';

/**
 * The person's bucket and its access key, saved together: the key goes to the CLI on stdin and into
 * the Keychain, and leaves this form once saved. Test tries the bucket as it is saved.
 */
export function BucketForm(props: {
  store: ShareStore;
  /** The bucket is the company's, so only the key is asked for. */
  keyOnly?: boolean;
  onSaved: () => Promise<void>;
}) {
  const { store } = props;
  const { bucket } = store;
  const call = useCall();
  const [provider, setProvider] = useState<Provider>(providerOf(bucket));
  const [name, setName] = useState(bucket?.bucket ?? '');
  const [endpoint, setEndpoint] = useState(bucket?.kind === 's3' ? bucket.endpoint : '');
  const [region, setRegion] = useState(bucket?.kind === 's3' ? bucket.region : '');
  const [access, setAccess] = useState('');
  const [secret, setSecret] = useState('');
  const [doing, setDoing] = useState<'save' | 'test'>();
  const [failure, setFailure] = useState<string>();
  const [tested, setTested] = useState<ShareStoreTest>();
  const kind = provider === 'gcs' ? 'gcs' : 's3';
  const same =
    bucket !== null &&
    bucket.kind === kind &&
    bucket.bucket === name.trim() &&
    (kind === 'gcs' || (bucket.endpoint === endpoint.trim() && bucket.region === region.trim()));
  const typed = Boolean(access || secret);
  const saved = same && store.key && !typed;
  const whole =
    Boolean(name.trim()) &&
    (kind === 'gcs' || Boolean(endpoint.trim() && region.trim())) &&
    (typed ? Boolean(access.trim() && secret.trim()) : store.key);
  const save = async () => {
    setDoing('save');
    setFailure(undefined);
    setTested(undefined);
    const done = await call('share.store.set', {
      kind,
      bucket: name.trim(),
      endpoint: endpoint.trim(),
      region: region.trim(),
      access: access.trim(),
      secret: secret.trim(),
    });
    if (done.ok) {
      setAccess('');
      setSecret('');
      await props.onSaved();
    } else setFailure(done.error.message);
    setDoing(undefined);
  };
  const test = async () => {
    setDoing('test');
    setFailure(undefined);
    const done = await call('share.store.test');
    if (done.ok) setTested(done.data);
    else setFailure(done.error.message);
    setDoing(undefined);
  };
  const text = (
    id: string,
    label: string,
    value: string,
    set: (value: string) => void,
    more = {},
  ) => (
    <Field id={id} label={label}>
      <Input
        id={id}
        value={value}
        autoComplete="off"
        spellCheck={false}
        className="font-mono text-xs"
        disabled={Boolean(doing)}
        onChange={(event) => set(event.target.value)}
        {...more}
      />
    </Field>
  );
  const key = { type: 'password', placeholder: same && store.key ? KEPT : undefined };
  return (
    <form
      data-testid="bucket-form"
      className="mt-4 grid gap-4"
      onSubmit={(event) => {
        event.preventDefault();
        if (whole && !doing) void save();
      }}
    >
      <div className="grid grid-cols-2 gap-4">
        {!props.keyOnly && (
          <>
            <Field id="bucket-provider" label="Provider">
              <NativeSelect
                id="bucket-provider"
                value={provider}
                disabled={Boolean(doing)}
                onChange={(event) => setProvider(event.target.value as Provider)}
              >
                {Object.entries(PROVIDERS).map(([id, { label }]) => (
                  <NativeSelectOption key={id} value={id}>
                    {label}
                  </NativeSelectOption>
                ))}
              </NativeSelect>
            </Field>
            {text('bucket-name', 'Bucket', name, setName, { placeholder: 'my-shares' })}
            {kind === 's3' &&
              text('bucket-endpoint', 'Endpoint', endpoint, setEndpoint, {
                placeholder: PROVIDERS[provider].endpoint,
              })}
            {kind === 's3' &&
              text('bucket-region', 'Region', region, setRegion, {
                placeholder: PROVIDERS[provider].region,
              })}
          </>
        )}
        {text(
          'bucket-access',
          kind === 'gcs' ? 'HMAC access ID' : 'Access key',
          access,
          setAccess,
          key,
        )}
        {text(
          'bucket-secret',
          kind === 'gcs' ? 'HMAC secret' : 'Secret key',
          secret,
          setSecret,
          key,
        )}
      </div>
      {failure && (
        <p role="alert" className="text-sm text-destructive">
          {failure}
        </p>
      )}
      <div className="flex items-center gap-2">
        <p className="mr-auto flex items-center gap-2 text-xs text-muted-foreground">
          <LockKeyhole aria-hidden className="size-3.5" /> Keys stay in the Keychain
        </p>
        <Button
          type="button"
          size="sm"
          variant="outline"
          data-testid="bucket-test"
          disabled={!saved || Boolean(doing)}
          title={saved ? undefined : 'Save it first'}
          onClick={() => void test()}
        >
          {doing === 'test' ? 'Testing...' : 'Test'}
        </Button>
        <Button
          type="submit"
          size="sm"
          data-testid="bucket-save"
          disabled={!whole || saved || Boolean(doing)}
        >
          {doing === 'save' ? 'Saving...' : 'Save'}
        </Button>
      </div>
      {tested && saved && <BucketChecks tested={tested} />}
    </form>
  );
}

function Field(props: { id: string; label: string; children: ReactNode }) {
  return (
    <div className="grid gap-2">
      <Label htmlFor={props.id}>{props.label}</Label>
      {props.children}
    </div>
  );
}
