import type { ApiRequest } from '@mesa/core/browser';

// The CLI omits empty lists and default runner settings when it saves a request.
function definition({
  params = [],
  checks = [],
  requiresScript = false,
  runnerHooks = {},
  ...request
}: ApiRequest) {
  const {
    input = null,
    output = null,
    saves = [],
    sets = [],
    skips = [],
    jumps = [],
    waitMs = 0,
    showStatus = false,
    blocked = null,
  } = runnerHooks;
  return JSON.stringify([
    request,
    params,
    checks,
    requiresScript,
    input,
    output,
    saves,
    sets,
    skips,
    jumps,
    waitMs,
    showStatus,
    blocked,
  ]);
}

/** Whether `request` differs from what is saved, past a rewrite that means the same. */
export const isDraft = (request: ApiRequest, saved?: ApiRequest) =>
  !saved || (request !== saved && definition(request) !== definition(saved));
