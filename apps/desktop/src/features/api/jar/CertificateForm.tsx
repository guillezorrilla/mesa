import type { ApiCertificates } from '@mesa/core/browser';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';

const blank = { origin: '', privateCa: '', clientCert: '' };
const fields = [
  ['origin', 'Origin', 'https://api.example'],
  ['privateCa', 'Private CA file', 'Absolute path on this Mac'],
  ['clientCert', 'Client certificate with key', 'Absolute path on this Mac'],
] as const;

/** Names the certificate files one origin uses. Only their paths are kept. */
export function CertificateForm({
  keep,
  disabled,
}: {
  keep: (certificates: ApiCertificates) => Promise<boolean>;
  disabled: boolean;
}) {
  const [values, setValues] = useState(blank);
  return (
    <form
      className="grid gap-3"
      action={async () => {
        const { origin, privateCa, clientCert } = values;
        const kept = await keep({
          origin: origin.trim(),
          ...(privateCa.trim() && { privateCa: privateCa.trim() }),
          ...(clientCert.trim() && { clientCert: clientCert.trim() }),
        });
        if (kept) setValues(blank);
      }}
    >
      {fields.map(([key, label, example]) => (
        <Label key={key} className="grid gap-1">
          {label}
          <Input
            required={key === 'origin'}
            autoComplete="off"
            spellCheck={false}
            placeholder={example}
            value={values[key]}
            onChange={(event) => setValues({ ...values, [key]: event.target.value })}
          />
        </Label>
      ))}
      <p className="text-muted-foreground text-xs">
        Only the paths are kept. The files stay where they are.
      </p>
      <Button
        type="submit"
        size="sm"
        variant="outline"
        className="justify-self-start"
        disabled={disabled || !(values.privateCa.trim() || values.clientCert.trim())}
      >
        Keep certificates
      </Button>
    </form>
  );
}
