// An invitation to a company's library, as rust/mesa-core/src/library/setup/invitation.rs reads it. Anyone
// can make one: what it says is shown as text, and Mesa checks it again before anything is joined.
import { oneLine } from './dom.js';
import { fromBase64url } from './link.js';

/** A repository at GitHub or Bitbucket: who owns it, and its name. */
const PLACE =
  /^(?:(?:https:\/\/|ssh:\/\/git@)(github\.com|bitbucket\.org)\/|git@(github\.com|bitbucket\.org):)([A-Za-z\d](?:[A-Za-z\d-]*[A-Za-z\d])?\/(?!\.{0,2}(?:\.git)?\/?$)[\w.-]+?)(?:\.git)?\/?$/;

function read(text) {
  const bytes = Uint8Array.from(fromBase64url(text), (c) => c.charCodeAt(0));
  try {
    return JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(bytes));
  } catch {
    return undefined;
  }
}

/**
 * What follows the `#` of an invitation: undefined when nothing does, and `broken` when it is not a whole
 * invitation. `app` is the form that opens Mesa, and `newer` one this page cannot read and a newer Mesa may.
 */
export function invitationAt(hash) {
  if (hash.length < 2) return undefined;
  const said = /^#[\w-]{1,4096}$/.test(hash) ? read(hash.slice(1)) : undefined;
  const app = `mesa://library${hash}`;
  if (Number.isSafeInteger(said?.v) && said.v > 1) return { newer: true, app };
  const place = said?.v === 1 && typeof said.url === 'string' ? PLACE.exec(said.url) : null;
  if (!place || typeof said.start !== 'string' || !/^[\da-f]{40}$/.test(said.start))
    return { broken: true };
  const [, https, ssh, path] = place;
  return {
    app,
    name: oneLine(said.name, 60),
    from: oneLine(said.from, 60),
    place: `${https ?? ssh}/${path}`,
  };
}
