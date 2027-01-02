// The send keys' pure rules, apart from the file that keeps them (sendKeys.ts).

/** For each place the person types in: the key of its send not yet answered, and the text it is for. */
export type SendKeys = Record<string, string>;

/** The key `text` goes with from `slot`: the same while it has no answer, else a `fresh` one. */
export function keyOf(keys: SendKeys, slot: string, text: string, fresh: string) {
  const kept = keys[slot] ?? '';
  const end = kept.indexOf(' ');
  return end > 0 && kept.slice(end + 1) === text ? kept.slice(0, end) : fresh;
}

export const withKey = (keys: SendKeys, slot: string, key: string, text: string): SendKeys => ({
  ...keys,
  [slot]: `${key} ${text}`,
});

/** Without `slot`'s send `key`; a newer one from there stays. */
export function withoutKey(keys: SendKeys, slot: string, key: string): SendKeys {
  if (!keys[slot]?.startsWith(`${key} `)) return keys;
  const { [slot]: _, ...rest } = keys;
  return rest;
}
