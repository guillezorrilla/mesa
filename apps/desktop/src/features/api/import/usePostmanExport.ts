import type { ApiCollection } from '@mesa/core/browser';
import { useAct } from '@/lib/calls/useAct';
import { useCall } from '@/lib/calls/useCommand';
import { useCopyText } from '@/lib/calls/useCopyText';

export function usePostmanExport() {
  const { acting, act } = useAct();
  const copy = useCopyText();
  const call = useCall();
  function template(collection: ApiCollection) {
    return act(async () => {
      const result = await call('api.export', collection);
      if (!result.ok) return { text: result.error.message, tone: 'alert' };
      await copy(JSON.stringify(result.data, null, 2), 'Postman v2.1 template');
      return undefined;
    });
  }
  return { acting, template };
}
