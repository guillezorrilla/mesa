import type {
  ApiAuthorization,
  ApiConnection,
  ApiImport,
  ApiLibrary,
  ApiPair,
  ApiRequest,
  ApiResponse,
  ApiUpload,
} from '@mesa/core/browser';
import { command, commandWithStdin } from '../spec';

export const apiCommands = {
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
      authorization?: ApiAuthorization;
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
      authorization?: ApiAuthorization;
      attempt: string;
      files?: ApiUpload[];
      once?: ApiPair[];
      connection?: ApiConnection;
    },
    ApiResponse
  >(
    () => ['api', 'send'],
    (data) => JSON.stringify(data),
  ),
};
