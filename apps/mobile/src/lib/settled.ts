/**
 * `value` as a promise `use()` reads in the same render, with no busy screen first: React looks at
 * these two fields before it suspends.
 */
export const settled = <T>(value: T): Promise<T> =>
  Object.assign(Promise.resolve(value), { status: 'fulfilled', value });
