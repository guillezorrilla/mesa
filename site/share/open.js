// A share fetched and opened in the browser: Web Crypto and the browser's gunzip, no code of ours.
import { oneLine } from './dom.js';

/** core's SEALED_MAX and UNPACKED_MAX (rust/mesa-core/src/sessions/share/seal/mod.rs). */
const SEALED_MAX = 500_000;
const UNPACKED_MAX = 20_000_000;
const AAD = new TextEncoder().encode('mesa-share-v1');
const VERSION = 1;
/** The layer round a bundle for the people of one company (rust/mesa-core/src/sessions/share/seal/company.rs). */
const COMPANY = 2;

/** Why a share cannot be shown, in words for the person. */
export class Shut extends Error {
  /** `app`: the Mesa app may open what this page cannot, or `'asked'` when only the person can know. */
  constructor(title, detail, app = false) {
    super(title);
    this.detail = detail;
    this.app = app;
  }
}

/** Nothing answered: no network, or a bucket that does not name this page's address. */
export class Unreached extends Shut {}

const CHANGED = () =>
  new Shut(
    'This link does not open the share',
    'The end of the link is its key, and this one does not fit. Copy the whole link again, or ask for a new one.',
  );
const TOO_BIG = () =>
  new Shut('This share is too big to open', 'Mesa does not make shares this big.');
const GONE = () =>
  new Shut(
    'This share is gone',
    'It expired, or the person who shared it took it back. Ask them for a new link.',
  );
/** A company's own server makes links of the same form, and the page cannot tell them apart. */
const NOT_HERE = () => {
  const gone = GONE();
  return new Shut(
    gone.message,
    `${gone.detail} If this session was shared through a company's own server, open the link in Mesa: this page reads only Mesa's own store.`,
    'asked',
  );
};
const UNREAD = () =>
  new Shut('This share cannot be read', 'Its contents are not in a format Mesa recognizes.');

/** The maker of the share wrote `name`: only its first words, as text. */
const forCompany = (name) => {
  const who = oneLine(name, 80);
  return new Shut(
    who ? `This session is for people at ${who}` : 'This session is for people in one company',
    'Open it in Mesa on your work Mac. If you do not work there, ask the person who sent it to you.',
    true,
  );
};

/** The bytes of `stream`, given up on past `max`. */
async function bytes(stream, max) {
  const parts = [];
  let size = 0;
  for (const reader = stream.getReader(); ; ) {
    const { done, value } = await reader.read();
    if (done) break;
    size += value.length;
    if (size > max) {
      reader.cancel().catch(() => {});
      throw TOO_BIG();
    }
    parts.push(value);
  }
  const whole = new Uint8Array(size);
  let at = 0;
  for (const part of parts) {
    whole.set(part, at);
    at += part.length;
  }
  return whole;
}

/** What the store's refusal means. */
async function refused(answer, share) {
  if (share.host) {
    if (answer.status === 403 || answer.status === 404) return GONE();
    return new Shut(
      'The bucket did not answer',
      `${share.host} said ${answer.status}. Try again later.`,
    );
  }
  const { error } = await answer.json().catch(() => ({}));
  if (error === 'unknown_share') return NOT_HERE();
  if (error === 'sharing_off')
    return new Shut(
      'Sharing is turned off for now',
      "Shares in Mesa's store cannot be opened. Try again later.",
    );
  if (error === 'not_configured' || error === 'not_found')
    return new Shut(
      'Sharing is not open yet',
      "Mesa's share store has not opened. Try again later.",
    );
  if (answer.status === 429)
    return new Shut('Too many requests', 'Wait a minute, then reload the page.');
  return new Shut('The share store did not answer', `It said ${answer.status}. Try again later.`);
}

/** The sealed bytes of `share` and when the store lets it go. */
export async function fetched(share, fetcher = fetch) {
  if (share.expires !== undefined && share.expires <= Date.now()) throw GONE();
  const answer = await fetcher(share.fetch, {
    // What was stopped or changed since the last look shows as it is now.
    cache: 'no-store',
    credentials: 'omit',
    redirect: 'error',
    referrerPolicy: 'no-referrer',
  }).catch(() => undefined);
  if (!answer)
    throw new Unreached(
      share.host ? 'The bucket cannot be reached' : 'The share store cannot be reached',
      share.host
        ? `This share is kept at ${share.host}. Check your network, then reload the page.`
        : 'Check your network, then reload the page.',
      // A bucket that names no web page still answers the app.
      share.host !== undefined,
    );
  if (!answer.ok) throw await refused(answer, share);
  const until = Date.parse(answer.headers.get('x-share-expires') ?? '');
  return {
    sealed: await bytes(answer.body, SEALED_MAX),
    expires: share.expires ?? (Number.isNaN(until) ? undefined : until),
  };
}

/** The bytes `key` opens in `sealed`: a nonce, the ciphertext and its tag. */
async function unsealed(sealed, key) {
  const raw = Uint8Array.from(atob(`${key.replaceAll('-', '+').replaceAll('_', '/')}=`), (c) =>
    c.charCodeAt(0),
  );
  const opener = await crypto.subtle.importKey('raw', raw, 'AES-GCM', false, ['decrypt']);
  const how = { name: 'AES-GCM', iv: sealed.subarray(0, 12), additionalData: AAD };
  return crypto.subtle.decrypt(how, opener, sealed.subarray(12));
}

/** The session `key` opens in `sealed`. */
export async function opened(sealed, key) {
  const packed = await unsealed(sealed, key).catch(() => {
    throw CHANGED();
  });
  const unpacked = new Blob([packed]).stream().pipeThrough(new DecompressionStream('gzip'));
  const text = await bytes(unpacked, UNPACKED_MAX).catch((why) => {
    throw why instanceof Shut ? why : UNREAD();
  });
  return bundle(new TextDecoder().decode(text));
}

const words = (v) => (typeof v === 'string' ? v : '');
const count = (v) => (Number.isSafeInteger(v) && v >= 0 ? v : 0);
const list = (v) => (Array.isArray(v) ? v.filter((x) => typeof x === 'object' && x !== null) : []);
const file = (f) => ({
  path: words(f.path),
  added: count(f.added),
  removed: count(f.removed),
  leftOut: f.leftOut === true,
});

/** The bundle in `text`, which anyone may have written: every field of its own type, and no other field. */
export function bundle(text) {
  let read;
  try {
    read = JSON.parse(text);
  } catch {
    throw UNREAD();
  }
  // Its session is sealed again, with a key that this page cannot have.
  if (read?.version === COMPANY && typeof read.company === 'string') throw forCompany(read.name);
  // Only Mesa validates and imports the template. Keep the web preview to the method alone.
  if (read?.version === 3 && read.kind === 'apiRequest') {
    const items = read.template?.item;
    const request = Array.isArray(items) && items.length === 1 && items[0]?.request;
    const method = request?.method;
    if (typeof method !== 'string' || !/^[A-Z]{1,16}$/.test(method) || !words(request.url))
      throw UNREAD();
    return { kind: 'apiRequest', method };
  }
  if (typeof read?.version === 'number' && read.version > VERSION)
    throw new Shut(
      'This share was made by a newer Mesa',
      'This page cannot read it yet. Update Mesa and open the link there.',
      true,
    );
  const root = session(read);
  if (read.crew !== undefined && !Array.isArray(read.crew)) throw UNREAD();
  root.crew = (read.crew ?? []).map((child, index) => {
    const member = session(child);
    if (!Number.isSafeInteger(child.parent) || child.parent < 0 || child.parent > index)
      throw UNREAD();
    member.parent = child.parent;
    if (child.report)
      member.report = { kind: words(child.report.kind), message: words(child.report.message) };
    return member;
  });
  return root;
}

function session(read) {
  if (read?.version !== VERSION || !Array.isArray(read.messages)) throw UNREAD();
  return {
    title: words(read.title),
    project: words(read.project),
    agent: words(read.agent),
    model: words(read.model),
    startedAt: words(read.startedAt),
    endedAt: words(read.endedAt),
    older: read.older === true,
    messages: list(read.messages).map((m) => ({
      from: words(m.from),
      text: words(m.text),
      output: words(m.output),
      steps: list(m.steps).map((s) => ({ line: words(s.line), status: words(s.status) })),
      edits: list(m.edits).map(file),
    })),
    files: list(read.diff?.files).map(file),
    patch: words(read.diff?.patch),
  };
}
