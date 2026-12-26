import { parseProfileLink, profileLink } from '../../links/profile-link.js';
import { isSessionId } from './id.js';

/** Profile-qualified navigation to a saved session. */
export const sessionUri = (id: string, profile: string) => profileLink('session', [id], profile);

/** An exact session destination, or null for malformed/other links; never selects a profile. */
export function parseSessionUri(value: string): { id: string; profile?: string } | null {
  const link = parseProfileLink(value, 'session');
  const [id, ...more] = link?.parts ?? [];
  if (!link || !id || more.length || !isSessionId(id)) return null;
  const { profile } = link.query;
  return { id, ...(profile ? { profile } : {}) };
}
