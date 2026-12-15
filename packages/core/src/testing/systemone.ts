/**
 * Workers AI's refusal once the account's free 10,000 Neurons of the day are used up: HTTP 429,
 * internal code 3036 (developers.cloudflare.com/workers-ai/platform/errors), in Cloudflare's REST
 * envelope. Simulated only: never drained from a real account.
 */
export const CLEF_QUOTA_BODY = {
  success: false,
  errors: [
    { code: 3036, message: 'You have used up your daily free allocation of 10,000 neurons' },
  ],
  messages: [],
  result: null,
};
