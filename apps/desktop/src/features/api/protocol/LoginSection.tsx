import type { ApiRequest } from '@mesa/core/browser';
import { LockOpen } from 'lucide-react';
import { useId } from 'react';
import { CenteredState } from '@/components/status/CenteredState';
import { AuthFrame } from '../editor/AuthFrame';
import { CredentialFields } from '../editor/CredentialFields';
import type { Typed } from '../editor/send/useTypedAuth';

/** Sign-in for a broker or a database, which take no header. */
export function LoginSection({
  auth,
  typed,
  onChange,
}: {
  auth: ApiRequest['auth'];
  typed: Typed;
  onChange: (auth: ApiRequest['auth']) => void;
}) {
  const id = useId();
  const on = auth === 'basic';
  return (
    <AuthFrame
      value={on ? 'basic' : 'none'}
      title={on ? 'Username and password' : 'No Auth'}
      groups={[[['basic', 'Username and password']], [['none', 'No Auth']]]}
      bare={!on}
      about={on ? 'You confirm the destination at each send.' : undefined}
      onChange={(kind) => onChange(kind === 'basic' ? 'basic' : undefined)}
    >
      {on && typed.credentials ? (
        <CredentialFields
          idPrefix={id}
          scheme="basic"
          credentials={typed.credentials}
          change={typed.setCredentials}
        />
      ) : (
        <CenteredState
          icon={LockOpen}
          title="No Auth"
          message="This request does not use any authorization."
        />
      )}
    </AuthFrame>
  );
}
