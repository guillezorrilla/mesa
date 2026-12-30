import type {
  ApiConnection,
  ApiContractInput,
  ApiContractReview,
  ApiImport,
  ApiLibrary,
  ApiPair,
  ApiRequest,
  ApiResponse,
} from '@mesa/core/browser';
import { command, commandWithStdin } from '../spec';
import { readHandoff, shareWorkspace } from './apiSharing';

export const apiCommands = {
  'api.contract': commandWithStdin<ApiContractInput, ApiContractReview>(
    () => ['api', 'contract'],
    (input) => JSON.stringify(input),
  ),
  'api.share': shareWorkspace,
  'api.handoff': readHandoff,
  'api.list': command<ApiLibrary>('api', 'list'),
  'api.save': commandWithStdin<ApiLibrary, ApiLibrary>(
    () => ['api', 'save'],
    (library) => JSON.stringify(library),
  ),
  'api.import': commandWithStdin<string, ApiImport>(
    () => ['api', 'import'],
    (source) => source,
  ),
  'api.snippet': commandWithStdin<
    {
      request: ApiRequest;
      variables: ApiPair[];
      language?: string;
      authorization?: Record<string, ApiPair>;
    },
    { snippet: string; notes: string[] }
  >(
    () => ['api', 'snippet'],
    (data) => JSON.stringify(data),
  ),
  'api.cancel': commandWithStdin<{ cancel: string }, { cancelled: boolean }>(
    () => ['api', 'send'],
    JSON.stringify,
  ),
  'api.send': commandWithStdin<
    {
      request: ApiRequest;
      variables: ApiPair[];
      authorization?: Record<string, ApiPair>;
      attempt: string;
      once?: ApiPair[];
      connection?: ApiConnection;
    },
    ApiResponse
  >(
    () => ['api', 'send'],
    (data) => JSON.stringify(data),
  ),
};
