// Per-caller rate limits: the Worker's rate-limit bindings, keyed by the caller's IP address.

/** Whether one more request from `key` may pass: a rate-limit binding, or a fake in tests. */
export type Limit = (key: string) => Promise<boolean>;

/** A broker without the binding (self-hosted) limits nothing. */
export const unlimited: Limit = async () => true;

/** The key a request is limited by: its IP address, which the broker never keeps. */
export const callerKey = (request: Request) => request.headers.get('cf-connecting-ip') ?? 'unknown';

/**
 * The network an address belongs to: an IPv4 address itself, and an IPv6 one's /64, which one
 * person holds whole, so its other addresses are no new allowance.
 */
export function networkOf(address: string) {
  if (!address.includes(':')) return address;
  const [head = '', tail] = address.toLowerCase().split('::');
  const groups = (part: string | undefined) => (part ? part.split(':') : []);
  const [start, end] = [groups(head), groups(tail)];
  const zeros = tail === undefined ? 0 : Math.max(0, 8 - start.length - end.length);
  return [...start, ...Array<string>(zeros).fill('0'), ...end]
    .slice(0, 4)
    .map((group) => group.replace(/^0+(?=.)/, ''))
    .join(':');
}
