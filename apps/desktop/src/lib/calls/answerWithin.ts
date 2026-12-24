import type { Result } from '@mesa/core';

/**
 * `reply`, or an internal failure naming `what` once `ms` pass without it; a reply after that is
 * dropped. The call itself runs on, unless its Command server was given the same limit.
 */
export function answerWithin<T>(reply: Promise<Result<T>>, ms: number, what: string) {
  let timer = 0;
  const late = new Promise<Result<T>>((resolve) => {
    timer = window.setTimeout(
      () =>
        resolve({
          ok: false,
          error: { code: 'internal', message: `${what} did not answer in ${ms / 1000} s` },
        }),
      ms,
    );
  });
  return Promise.race([reply, late]).finally(() => window.clearTimeout(timer));
}
