import { CODEX_REVIEW_TITLE } from '@mesa/core/browser';
import { type Message, useToast } from '@/components/status/Toast';
import { useCall } from '@/lib/calls/useCommand';

/** The Codex note as one alert, for a place with no room to show it as a card or a dialog. */
export const codexReviewMessage = (review: string): Message => ({
  text: `${CODEX_REVIEW_TITLE}. ${review}`,
  tone: 'alert',
});

/**
 * Updates Mesa's hooks (`mesa hooks install`). When that changed Codex's hook commands, Codex
 * runs none of them until the person approves them, so the result carries core's hint on how
 * (`codexReview`); Mesa never writes Codex's trust itself.
 */
export function useUpdateHooks() {
  const call = useCall();
  const toast = useToast();
  return async (onError: (message: string) => void = toast) => {
    const reply = await call('hooks.install');
    if (!reply.ok) {
      onError(reply.error.message);
      return undefined;
    }
    const result = reply.data;
    return { result, codexReview: result.codex.changed ? result.codex.hint : undefined };
  };
}
