import { useActionState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Button } from '@/components/ui/button';

/** Signs a machine out of `of`, a host or one account there, and says why when it could not. */
export function SignOut({ of, onOut }: { of: string; onOut: () => Promise<string | undefined> }) {
  const [failed, signOut, leaving] = useActionState(() => onOut(), undefined);
  return (
    <form action={signOut} className="contents">
      <Button
        type="submit"
        size="sm"
        variant="ghost"
        className="-mr-3"
        disabled={leaving}
        aria-label={`Sign out of ${of}`}
      >
        {leaving ? 'Signing out' : 'Sign out'}
      </Button>
      <ErrorLine>{failed}</ErrorLine>
    </form>
  );
}
