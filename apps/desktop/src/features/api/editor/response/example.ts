import type { ApiExample, ApiRequest, ApiResponse } from '@mesa/core/browser';

const most = 20;
const limit = 1 << 20;

/** What the example button of a response does, or why it cannot. */
export function exampleOf(request: ApiRequest, response: ApiResponse, stale: boolean) {
  const examples = request.examples ?? [];
  const saved = examples.some(
    (item) => item.status === response.status && (item.responseBody ?? '') === response.body,
  );
  const problem = saved
    ? 'Example saved'
    : stale
      ? 'Send again to save an example of the changed request'
      : response.exchange?.binary || response.exchange?.incomplete
        ? 'Only a complete text response can be an example'
        : examples.length >= most
          ? 'Remove an example first. A request keeps up to 20'
          : new TextEncoder().encode(response.body).length > limit
            ? 'Examples hold up to 1 MiB'
            : undefined;
  const example = (): ApiExample => ({
    id: crypto.randomUUID(),
    name: `${response.status} ${response.reasonPhrase ?? ''}`.trim(),
    method: request.method,
    url: request.url,
    status: response.status,
    responseHeaders: response.headers.filter((row) => row.key.toLowerCase() !== 'set-cookie'),
    responseBody: response.body,
  });
  return { saved, problem, next: () => [...examples, example()] };
}
