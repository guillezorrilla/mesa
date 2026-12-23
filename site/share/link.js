// A share's address (ADR-0041), as rust/mesa-core/src/sessions/share/link.rs reads it: whole or not at all.

/** The site's address, and the one it had before, where the same pages still are. */
const SITE = 'https://mesaai.dev';
const BEFORE = 'https://mesa-hq.pages.dev';
const STORE = 'https://broker.mesaai.dev';
const LONGEST = 2048;
const SIGNED =
  /^https:\/\/([a-z0-9-]+(?:\.[a-z0-9-]+)+)(:[1-9]\d{0,4})?\/(?:[\w-][\w.-]*\/)+([\w-]{22})\?X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Credential=[\w%.-]+&X-Amz-Date=(\d{8}T\d{6}Z)&X-Amz-Expires=([1-9]\d{0,5})&X-Amz-SignedHeaders=host&X-Amz-Signature=[0-9a-f]{64}$/;

/** The bytes a base64url spells, one a character; none when it spells nothing. */
export const fromBase64url = (base64url) => {
  try {
    return atob(base64url.replaceAll('-', '+').replaceAll('_', '/'));
  } catch {
    return '';
  }
};

/** The one spelling of `text` in base64url. */
const spelled = (text) => btoa(text).replaceAll('+', '-').replaceAll('/', '_').replaceAll('=', '');

/** A signed address of someone's own bucket: its host, the share's id and when it ends. */
function signed(url) {
  const found = url.length <= LONGEST ? SIGNED.exec(url) : null;
  if (!found) return undefined;
  const [, name, port = '', id, at, seconds] = found;
  // An address by number is no name a person can judge.
  const top = /\.([a-z]+|xn--[a-z0-9-]*)$/.test(name) && !/(^|\.)-|-(\.|$)/.test(name);
  if (!top || Number(port.slice(1)) > 65535) return undefined;
  const start = at.replace(/(....)(..)(..)T(..)(..)(..)Z/, '$1-$2-$3T$4:$5:$6Z');
  const expires = Date.parse(start) + Number(seconds) * 1000;
  if (Number.isNaN(expires) || Number(seconds) > 604800) return undefined;
  return { host: name + port, id, expires };
}

/**
 * The share `location` names, or undefined: `fetch` is where its bytes are, `host` the bucket's
 * when it is someone's own.
 */
export function shareAt({ pathname, search, hash }) {
  if (search) return undefined;
  const mesa = /^\/s\/([\w-]{22})$/.exec(pathname);
  if (mesa && /^#[\w-]{43}$/.test(hash)) {
    const [, id] = mesa;
    return {
      id,
      key: hash.slice(1),
      fetch: `${STORE}/shares/${id}`,
      app: `mesa://share/${id}${hash}`,
    };
  }
  const own = pathname === '/b' && /^#([\w-]{43})\.([\w-]+)$/.exec(hash);
  if (!own) return undefined;
  const address = fromBase64url(own[2]);
  const at = signed(address);
  if (!at || spelled(address) !== own[2]) return undefined;
  return {
    ...at,
    key: own[1],
    fetch: address,
    app: `mesa://bucket${hash}`,
  };
}

/**
 * This page at the site's other address, for a bucket that does not answer it here. One set up before
 * mesaai.dev lets only the address from before read it, so the page goes there by `itself`. Back is for
 * the person to choose, for a bucket that names mesaai.dev alone and was away for a moment.
 */
export function elsewhere({ origin, pathname, hash }) {
  if (pathname !== '/b') return undefined;
  if (origin === SITE) return { itself: true, url: `${BEFORE}/b${hash}` };
  return origin === BEFORE ? { itself: false, url: `${SITE}/b${hash}` } : undefined;
}

/** Where a report goes. */
export const REPORTS = `${STORE}/feedback`;
