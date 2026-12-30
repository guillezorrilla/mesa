import type {
  ApiCheck,
  ApiCollection,
  ApiOutcome,
  ApiRequest,
  ApiResponse,
  ApiSuggestion,
} from '@mesa/core/browser';
import { useState, useTransition } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import { unseen } from './check';

/** Where a collection was drafted from. */
export type Source = Pick<NonNullable<ApiCollection['source']>, 'project' | 'checkout' | 'file'>;
/** The operation a request calls, in the OpenAPI file of its source. */
export type Contract = Source & Pick<ApiRequest, 'method' | 'url'>;

export const contractOf = (
  { method, url }: ApiRequest,
  { project, checkout, file }: Source,
): Contract | undefined =>
  /\.(json|ya?ml)$/.test(file) ? { project, checkout, file, method, url } : undefined;

/** Rechecks `response` or asks for more tests. It sends nothing. */
export function useChecks({
  checks,
  response,
  contract,
  onRechecked,
}: {
  checks: ApiCheck[];
  response?: ApiResponse;
  contract?: Contract;
  onRechecked?: (response: ApiResponse, checked: ApiCheck[], outcomes: ApiOutcome[]) => void;
}) {
  const call = useCall();
  const [reply, setReply] = useState<{
    response: ApiResponse;
    checks: string;
    suggestions?: ApiSuggestion[];
    note?: string;
    error?: string;
  }>();
  const signature = JSON.stringify(checks);
  const current =
    reply && reply.response === response && reply.checks === signature ? reply : undefined;
  const [running, startRun] = useTransition();
  const [suggesting, startSuggest] = useTransition();
  const run = () => {
    if (!response) return;
    startRun(async () => {
      const result = await call('api.check', { checks, response });
      if (!result.ok) return setReply({ response, checks: signature, error: result.error.message });
      setReply(undefined);
      onRechecked?.(response, checks, result.data.outcomes);
    });
  };
  const suggest = () => {
    if (!response) return;
    startSuggest(async () => {
      let result = await call('api.check', { checks, response, contract });
      let unread: string | undefined;
      // A moved checkout or a broken file still leaves what the response itself suggests.
      if (!result.ok && contract) {
        unread = `Contract not used. ${result.error.message}`;
        result = await call('api.check', { checks, response });
      }
      if (!result.ok) return setReply({ response, checks: signature, error: result.error.message });
      const { suggestions, note } = result.data;
      setReply({
        response,
        checks: signature,
        suggestions: unseen(suggestions, checks),
        note: unread ?? note ?? undefined,
      });
    });
  };
  return { ...current, running, suggesting, run, suggest, close: () => setReply(undefined) };
}
