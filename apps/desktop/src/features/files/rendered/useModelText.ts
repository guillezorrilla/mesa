import { useSyncExternalStore } from 'react';
import type { TextModel } from '../editor/monaco/loadMonaco';

/** The text of `model` as it is now. */
export function useModelText(model: TextModel) {
  const changed = (tell: () => void) => {
    const listening = model.onDidChangeContent(tell);
    return () => listening.dispose();
  };
  return useSyncExternalStore(changed, () => model.getValue());
}
