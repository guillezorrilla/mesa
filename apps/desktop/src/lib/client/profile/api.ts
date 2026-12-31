import type { GitChange } from '@mesa/core';
import type {
  ApiAsk,
  ApiAsked,
  ApiAuthorization,
  ApiAutomation,
  ApiAutomationAction,
  ApiCheck,
  ApiCollection,
  ApiConnection,
  ApiContractInput,
  ApiContractReview,
  ApiDraft,
  ApiFiltered,
  ApiImport,
  ApiImportMember,
  ApiJar,
  ApiJarAction,
  ApiLibrary,
  ApiOutcome,
  ApiPair,
  ApiPlanInput,
  ApiPlanRow,
  ApiProposal,
  ApiQuery,
  ApiRequest,
  ApiResponse,
  ApiRun,
  ApiRunReport,
  ApiSecrets,
  ApiSuggestion,
  ApiToken,
  ApiTokenAsk,
  ApiUpload,
} from '@mesa/core/browser';
import { type At, at, command, commandWithStdin } from '../spec';
import { readHandoff, reconcileHandoff, shareWorkspace } from './apiSharing';

/** The code a question is about: none without a project. */
type Code = { project?: string; checkout?: string };
const codeArgs = ({ project, checkout }: Code) => [
  ...(project ? [`--project=${project}`] : []),
  ...(project && checkout ? [`--checkout=${checkout}`] : []),
];

export const apiCommands = {
  'api.contract': commandWithStdin<ApiContractInput, ApiContractReview | { written: string }>(
    () => ['api', 'contract'],
    (input) => JSON.stringify(input),
  ),
  'api.share': shareWorkspace,
  'api.handoff': readHandoff,
  'api.reconcileHandoff': reconcileHandoff,
  'api.automation': commandWithStdin<ApiAutomationAction, ApiAutomation>(
    () => ['api', 'automation'],
    (action) => JSON.stringify(action),
  ),
  'api.list': command<ApiLibrary>('api', 'list', '--secrets'),
  /** Null forgets one. */
  'api.secrets': commandWithStdin<{ workspace: string; set?: ApiSecrets['auth'] }, ApiSecrets>(
    () => ['api', 'secrets'],
    (input) => JSON.stringify(input),
  ),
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
    // Saving blanks over values that could not be read would lose them.
    ({ secretsUnavailable }) => ['api', 'save', ...(secretsUnavailable ? [] : ['--secrets'])],
    (library) => JSON.stringify({ ...library, secretsUnavailable: undefined }),
  ),
  'api.schema': commandWithStdin<string, ApiQuery[]>(
    () => ['api', 'schema'],
    (source) => source,
  ),
  'api.import': commandWithStdin<string, ApiImport>(
    () => ['api', 'import'],
    (source) => source,
  ),
  /** A ZIP as base64, or files that may name one another. */
  'api.archive': commandWithStdin<
    { zip: string } | { files: { file: string; text: string }[] },
    ApiImportMember[]
  >(
    () => ['api', 'archive'],
    (input) => ('zip' in input ? `base64:${input.zip}` : JSON.stringify(input)),
  ),
  'api.export': commandWithStdin<ApiCollection, object>(
    () => ['api', 'export'],
    (collection) => JSON.stringify(collection),
  ),
  'api.plan': commandWithStdin<ApiPlanInput, ApiPlanRow[]>(
    () => ['api', 'plan'],
    (data) => JSON.stringify(data),
  ),
  /** Rechecks a captured response, sending nothing. A contract adds what its project's file promises. */
  'api.check': commandWithStdin<
    {
      checks: ApiCheck[];
      response: ApiResponse;
      contract?: Code & { file: string; method: string; url: string };
    },
    { outcomes: ApiOutcome[]; suggestions: ApiSuggestion[]; note: string | null }
  >(
    ({ contract }) => ['api', 'check', ...codeArgs(contract ?? {})],
    ({ checks, response, contract }) =>
      JSON.stringify({
        checks,
        response,
        contract: contract && {
          file: contract.file,
          method: contract.method,
          url: contract.url,
        },
      }),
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
  /** The sanitized message for an agent; nothing is sent. */
  'api.investigate': commandWithStdin<Code & { ask: ApiAsk }, ApiAsked>(
    (code) => ['api', 'investigate', ...codeArgs(code)],
    ({ ask }) => JSON.stringify(ask),
  ),
  /** What an agent's reply proposes; nothing is applied. */
  'api.proposal': commandWithStdin<
    Code & { revision?: string; reply: string; request?: ApiRequest },
    ApiProposal
  >(
    ({ revision, ...code }) => [
      'api',
      'proposal',
      ...codeArgs(code),
      ...(revision ? [`--revision=${revision}`] : []),
    ],
    ({ reply, request }) => JSON.stringify({ reply, request }),
  ),
  'api.run': commandWithStdin<ApiRun, ApiRunReport>(
    () => ['api', 'run'],
    (data) => JSON.stringify(data),
  ),
  'api.report': commandWithStdin<
    { format: 'junit' | 'html'; report: ApiRunReport },
    { text: string }
  >(
    ({ format }) => ['api', 'report', format],
    ({ report }) => JSON.stringify(report),
  ),
  'api.cancelRun': commandWithStdin<{ runId: string }, { cancelled: boolean }>(
    () => ['api', 'cancel'],
    (data) => JSON.stringify(data),
  ),
  'api.token': commandWithStdin<ApiTokenAsk, ApiToken>(
    () => ['api', 'token'],
    (ask) => JSON.stringify(ask),
  ),
  'api.cancel': commandWithStdin<{ cancel: string }, { cancelled: boolean }>(
    () => ['api', 'send'],
    JSON.stringify,
  ),
  'api.filter': commandWithStdin<{ query: string; body: string }, ApiFiltered>(
    () => ['api', 'filter'],
    (input) => JSON.stringify(input),
  ),
  'api.browserTest': commandWithStdin<
    ApiCollection,
    { code: string; pages: number; calls: number }
  >(
    () => ['api', 'browser-test'],
    (collection) => JSON.stringify(collection),
  ),
  'api.jar': commandWithStdin<ApiJarAction, ApiJar>(
    () => ['api', 'jar'],
    (action) => JSON.stringify(action),
  ),
  'api.send': commandWithStdin<
    {
      /** The workspace whose kept cookies and certificates this send may use. */
      jar?: string;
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
