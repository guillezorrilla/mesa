import type { ApiImport, ApiLibrary, ApiPair, ApiRequest, ApiResponse } from '@mesa/core/browser';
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
    { request: ApiRequest; variables: ApiPair[] },
    { snippet: string }
  >(
    () => ['api', 'snippet'],
    (data) => JSON.stringify(data),
  ),
  'api.send': commandWithStdin<{ request: ApiRequest; variables: ApiPair[] }, ApiResponse>(
    () => ['api', 'send'],
    (data) => JSON.stringify(data),
  ),
};
