import type { GitChange } from '@mesa/core';
import type {
  ApiCollection,
  ApiConnection,
  ApiDraft,
  ApiImport,
  ApiImportMember,
  ApiLibrary,
  ApiPair,
  ApiPlanInput,
  ApiPlanRow,
  ApiRequest,
  ApiResponse,
} from '@mesa/core/browser';
import { type At, at, command, commandWithStdin } from '../spec';

export const apiCommands = {
  'api.list': command<ApiLibrary>('api', 'list'),
  'api.draft': commandWithStdin<
    At & { changes: GitChange[]; branch?: string; known?: string; owners?: ApiDraft['owners'] },
    ApiDraft | { unchanged: true }
  >(
    ({ project, checkout }) => ['api', 'draft', project, ...at(checkout)],
    ({ changes, branch, known, owners }) => JSON.stringify({ changes, branch, known, owners }),
  ),
  'api.resolveDraft': commandWithStdin<
    At & {
      mine: ApiRequest;
      incoming: ApiRequest;
      baseline?: ApiDraft['baselines'][string];
      accepted?: string;
    },
    ApiRequest
  >(
    ({ project, checkout }) => ['api', 'draft', project, ...at(checkout)],
    ({ mine, incoming, baseline, accepted }) =>
      JSON.stringify({ resolve: { mine, incoming, baseline, accepted } }),
  ),
  'api.save': commandWithStdin<ApiLibrary, ApiLibrary>(
    () => ['api', 'save'],
    (library) => JSON.stringify(library),
  ),
  'api.import': commandWithStdin<string, ApiImport>(
    () => ['api', 'import'],
    (source) => source,
  ),
  'api.archive': commandWithStdin<string, ApiImportMember[]>(
    () => ['api', 'archive'],
    (encoded) => `base64:${encoded}`,
  ),
  'api.export': commandWithStdin<ApiCollection, object>(
    () => ['api', 'export'],
    (collection) => JSON.stringify(collection),
  ),
  'api.plan': commandWithStdin<ApiPlanInput, ApiPlanRow[]>(
    () => ['api', 'plan'],
    (data) => JSON.stringify(data),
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
