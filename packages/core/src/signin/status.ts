/** `mesa sign-in status`: how the company sign-in stands (CONTEXT.md). */
export type SignInStatus = {
  /** None when the company names no provider. `tested`: tried with a real account. */
  provider: { id: 'google' | 'microsoft' | 'oidc'; name: string; tested: boolean } | null;
  required: boolean;
  /** Why nothing starts; none while it may. */
  locked: {
    reason:
      | 'nobody'
      | 'provider_changed'
      | 'company'
      | 'clock_moved_back'
      | 'grace_over'
      | 'keychain';
    message: string;
  } | null;
  person: { id: string; name: string | null; email: string | null; company: string } | null;
  checkedAt: string | null;
  goodUntil: string | null;
  /** The code of why the last check did not work. */
  lastError: string | null;
  /** A sign-in that waits for the browser, and its address. */
  waiting: { url: string } | null;
  /** Why nobody can sign in, for the IT team. */
  problem: string | null;
};
