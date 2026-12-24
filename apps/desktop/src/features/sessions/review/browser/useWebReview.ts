import { said } from '@/components/status/Toast';
import { useAct } from '@/lib/calls/useAct';
import { useCall, useCommand } from '@/lib/calls/useCommand';

/** What was asked of the session about its web pages, and the ways to act on one. */
export function useWebReview(sessionId: string) {
  const call = useCall();
  const { act, acting } = useAct();
  const profile = useCommand('profile.get');
  const responses = useCommand('review.responses', { id: sessionId });
  return {
    act,
    acting,
    profile: profile.data?.profile,
    reviews: responses.data?.reviews,
    refresh: () => void responses.refresh(),
    openExternal: (url: string) =>
      void act(async () => {
        const result = await call('browser.external', { url });
        return result.ok
          ? said('Opened in default browser')
          : { text: result.error.message, tone: 'alert' };
      }),
  };
}
