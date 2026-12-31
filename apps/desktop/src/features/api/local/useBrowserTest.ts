import type { ApiCollection } from '@mesa/core/browser';
import { useAct } from '@/lib/calls/useAct';
import { useCall } from '@/lib/calls/useCommand';
import { useSaveText } from '@/lib/calls/useSaveText';

const page = (request: ApiCollection['requests'][number]) =>
  request.method === 'GET' &&
  request.examples?.[0]?.responseHeaders?.some(
    ({ key, value }) => key.toLowerCase() === 'content-type' && value.startsWith('text/html'),
  );

/** Writes a Playwright test for the pages of a captured collection. Undefined when it has none. */
export function useBrowserTest(collection?: ApiCollection) {
  const { acting, act } = useAct();
  const save = useSaveText();
  const call = useCall();
  if (!collection?.requests.some(page)) return undefined;
  return {
    acting,
    write: () =>
      act(async () => {
        const result = await call('api.browserTest', collection);
        if (!result.ok) return { text: result.error.message, tone: 'alert' };
        await save('mesa-browser.spec.ts', result.data.code);
        return undefined;
      }),
  };
}
