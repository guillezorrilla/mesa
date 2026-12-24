const component = (value: string) =>
  encodeURIComponent(value).replace(
    /[!'()*]/g,
    (character) => `%${character.charCodeAt(0).toString(16).toUpperCase()}`,
  );

/** `mesa://<kind>/<parts>` for one profile; RFC 3986 encodes each component. */
export const profileLink = (kind: string, parts: readonly string[], profile: string) =>
  `mesa://${kind}/${parts.map(component).join('/')}?profile=${component(profile)}`;

const hasControl = (value: string) =>
  [...value].some((character) => {
    const code = character.charCodeAt(0);
    return code < 32 || code === 127;
  });

/**
 * The decoded parts and query of an exact `mesa://<kind>/` link, or null for a malformed or other
 * one: only `profile` and the `allowed` keys, each once and with a value. It selects no profile.
 */
export function parseProfileLink(
  value: string,
  kind: string,
  allowed: readonly string[] = [],
): { parts: string[]; query: Record<string, string | undefined> } | null {
  if (hasControl(value)) return null;
  try {
    const url = new URL(value);
    const keys = [...url.searchParams.keys()];
    if (
      url.protocol !== 'mesa:' ||
      url.hostname !== kind ||
      url.username ||
      url.password ||
      url.port ||
      url.hash ||
      !url.pathname.startsWith('/') ||
      new Set(keys).size !== keys.length ||
      keys.some((key) => key !== 'profile' && !allowed.includes(key))
    )
      return null;
    // As written: `url.pathname` has folded its dots.
    const [path = ''] = value.slice(`mesa://${kind}/`.length).split(/[?#]/, 1);
    const parts = path.split('/').map(decodeURIComponent);
    // URLSearchParams replaces broken UTF-8; validate the original query before reading it.
    decodeURIComponent(url.search.replaceAll('+', ' '));
    const query = Object.fromEntries(url.searchParams);
    if ([...parts, ...Object.values(query)].some((text) => !text.trim() || hasControl(text)))
      return null;
    return { parts, query };
  } catch {
    return null;
  }
}
