/** Profile-local definitions. Exchanges are deliberately separate from the saved library. */
export type ApiLibrary = {
  revision: number;
  activeWorkspace?: string;
  workspaces: ApiWorkspace[];
  undoUnavailable?: boolean;
  /** The saved secret values could not be read, so their variables are blank. */
  secretsUnavailable?: boolean;
  importUndo?: {
    revision: number;
    counts: string;
    destinations: {
      before: ApiWorkspace;
      draft: ApiWorkspace;
      previousView?: ApiWorkspace['view'];
      appliedView?: ApiWorkspace['view'];
    }[];
  };
};
export type ApiWorkspace = {
  id: string;
  name: string;
  archived?: boolean;
  presets?: ApiPreset[];
  defaults?: ApiSettings;
  view?: { current?: string; activeEnv?: string; tabs?: string[] };
  collections: ApiCollection[];
  environments: ApiEnvironment[];
};
export type ApiEnvironment = { id: string; postmanId?: string; name: string; variables: ApiPair[] };
export type ApiAuthScheme =
  | 'basic'
  | 'digest'
  | 'ntlm'
  | 'awsSigV4'
  | 'jwt'
  | 'asap'
  | 'oauth1'
  | 'oauth2'
  | 'oauth2Pkce'
  | 'hawk'
  | 'edgeGrid';
export type ApiAuthorization = Record<string, ApiPair | ApiAuthScheme | 'none'>;
export type ApiCollection = {
  id: string;
  postmanId?: string;
  name: string;
  source?: { project: string; checkout?: string; session: string; file: string };
  description: string;
  variables: ApiPair[];
  requests: ApiRequest[];
  authorization?: ApiAuthorization;
  origin?: {
    checkout?: string;
    project: string;
    session: string;
    file: string;
    head: string | null;
    /** The generated `{{baseUrl}}`, to tell a new port from an edited one. */
    baseUrl?: string;
    owners: Record<string, string>;
    accepted?: Record<string, string>;
    baselines?: ApiDraft['baselines'];
  };
};
export type ApiPair = { key: string; value: string; enabled: boolean; description: string };
export type ApiEncodedPair = { part: string; description: string; enabled: boolean };
export type ApiPreset = { name: string } & (
  | { kind: 'headers'; rows: ApiPair[] }
  | { kind: 'params'; rows: ApiEncodedPair[] }
);
export type ApiBodyDraft = {
  mode: 'none' | 'raw' | 'form-data' | 'x-www-form-urlencoded' | 'binary' | 'GraphQL';
  format: 'JSON' | 'Text' | 'JavaScript' | 'HTML' | 'XML';
  raw?: string;
  form?: ApiEncodedPair[];
  multipart?: (ApiPair & { file?: boolean })[];
  file?: string;
  query?: string;
  variables?: string;
};
export type ApiProtocol =
  | { kind: 'Socket.IO'; event: string; expected: string }
  | {
      kind: 'Kafka';
      schema?: string;
      operation: 'Consume' | 'Produce';
      topic: string;
      offset: string;
      count: number;
      expected: string;
    }
  | { kind: 'MQTT'; qos?: 0 | 1 | 2; retain?: boolean; topic: string; expected: string }
  | { kind: 'WebSocket'; binary?: boolean; expected: string }
  | { kind: 'gRPC'; expected?: string; schema: string; method: string }
  | { kind: 'GraphQL'; stream?: boolean; schema: string; operationName: string; variables: string }
  | {
      kind: 'MCP';
      method: string;
      /** The only tools this request may list or call. */
      tools?: string[];
    }
  | {
      kind: 'AI';
      provider: 'OpenAI' | 'Anthropic';
      model: string;
      system?: string;
      maxTokens?: number;
      temperature?: number;
      stream?: boolean;
      expected?: string;
    }
  | { kind: 'Data'; limit: number; write?: boolean }
  | { kind: 'SOAP'; action: string; version?: '1.1' | '1.2' }
  | { kind: 'SSE'; lastEventId: string; eventName: string };
export type ApiQuery = { name: string; body: string; variables: Record<string, null> };
export type ApiEvent =
  | { type: 'connected'; pendingAck?: boolean }
  | { type: 'puback'; messageSequence: number }
  | { type: 'closed'; code: number | null }
  | { type: 'grpc'; code: number; headers: string[]; trailers: string[] }
  | {
      type: 'message';
      binaryBytes?: number;
      qos?: number;
      retained?: boolean;
      offset?: string;
      receivedAt?: number;
      sequence: number;
      direction: 'Sent' | 'Received';
      data: unknown;
      matches: boolean;
    }
  | { type: 'status'; status: number; contentType: string }
  /** What a model has said so far. */
  | { type: 'delta'; text: string }
  | {
      type: 'ai';
      error?: string;
      text?: string;
      model?: string | null;
      stopReason?: string | null;
      usage?: { input: number | null; output: number | null };
      matches?: boolean;
    }
  | {
      type: 'rows';
      columns: string[];
      rows: unknown[][];
      truncated: boolean;
      changed: number | null;
    }
  | { type: 'tables'; tables: { name: string; columns: { name: string; type: string }[] }[] }
  | { type: 'methods'; methods: ApiRpc[] }
  | { type: 'graphql'; sequence?: number; data: unknown; errors: unknown[] | null }
  | { type: 'soap'; xml: string; fault: boolean }
  | {
      type: 'mcp';
      sequence: number;
      method: string;
      result: unknown;
      failed?: boolean;
      /** Sent by the server while it worked on the answer. */
      notice?: boolean;
    }
  | {
      type: 'event';
      name: string;
      data: string;
      id: string;
      sequence: number;
      receivedAt: number;
      retryMs: number | null;
      matches: boolean;
    };
/** One method a gRPC server lists, with an empty message of its input. */
export type ApiRpc = {
  name: string;
  input: unknown;
  clientStreaming: boolean;
  serverStreaming: boolean;
};
/** Send-only bytes. A multipart index counts disabled rows too. */
export type ApiUpload = { index?: number; key?: string; name: string; base64: string };
export type ApiRequest = {
  client?: ApiProtocol;
  id: string;
  postmanId?: string;
  name: string;
  folder: string;
  method: string;
  url: string;
  params?: ApiEncodedPair[];
  bodyDraft?: ApiBodyDraft;
  headers: ApiPair[];
  body: string;
  description: string;
  settings: ApiSettings;
  auth?: 'inherit' | 'blocked' | ApiAuthScheme;
  checks?: ApiCheck[];
  examples?: ApiExample[];
  requiresScript?: boolean;
  runnerHooks?: {
    input?: { name: string; source: string } | null;
    output?: { name: string; source: string } | null;
    /** Further captures of the same response. */
    saves?: { name: string; source: string }[];
    /** Values a pre-request script gives, literal or generated such as `{{$guid}}`. */
    sets?: { name: string; value: string }[];
    /** When a run leaves this request out: always, or by a variable. */
    skips?: { name?: string; equals?: string; unless?: boolean }[];
    /** Which request a run goes to next, or null to end the row. The last that holds wins. */
    jumps?: { to: string | null; when?: ApiCheck; unless?: boolean }[];
    waitMs?: number;
    showStatus?: boolean;
    blocked?: 'script' | 'package' | 'completion' | 'visualizer' | null;
  };
};
export type ApiCheck =
  | { kind: 'status'; value: number }
  /** Codes or classes separated by commas, such as `200, 201` or `2xx`. */
  | { kind: 'statusIn'; value: string }
  | { kind: 'withinMs'; value: number }
  | { kind: 'bodyContains'; value: string }
  | { kind: 'jsonPointer'; value: string }
  /** An empty `equals` accepts any value. */
  | { kind: 'header'; value: { name: string; equals: string } }
  | { kind: 'headerContains'; value: { name: string; contains: string } }
  | { kind: 'jsonType'; value: { pointer: string; type: ApiJsonType } }
  /** Text within a string or one item of an array, as JSON text. */
  | { kind: 'jsonContains'; value: { pointer: string; contains: string } }
  /** `equals` is JSON text, since parsing would round a large ID. */
  | { kind: 'jsonEquals'; value: { pointer: string; equals: string } }
  /** A number, or with `length` the size of a list or text. */
  | {
      kind: 'jsonCompare';
      value: { pointer: string; length?: boolean; relation: ApiRelation; than: number };
    }
  /** Text a JavaScript pattern finds something in. */
  | { kind: 'jsonMatches'; value: { pointer: string; pattern: string; ignoreCase?: boolean } }
  | { kind: 'headerMatches'; value: { name: string; pattern: string; ignoreCase?: boolean } }
  /** `schema` is the JSON text of a JSON Schema. */
  | { kind: 'jsonSchema'; value: { pointer: string; schema: string } }
  /** Passes when the inner check does not. */
  | { kind: 'not'; value: ApiCheck };
export type ApiRelation = 'above' | 'atLeast' | 'below' | 'atMost' | 'equal';
/** A response kept beside its request. Credentials are masked before it is stored. */
export type ApiExample = {
  id: string;
  name: string;
  method: string;
  url: string;
  headers?: ApiPair[];
  body?: string;
  status: number;
  responseHeaders?: ApiPair[];
  responseBody?: string;
};
/** What was typed in Authorization, by the ID of its request or collection, then by the app's key. */
export type ApiSecrets = { auth: Record<string, Record<string, unknown>> };
/** What a workspace keeps between sends. A cookie's value is never shown. */
export type ApiJar = {
  cookies: { host: string; key: string; path: string; secure: boolean; expires: number | null }[];
  certificates: ApiCertificates[];
};
export type ApiCertificates = {
  origin: string;
  privateCa?: string | null;
  clientCert?: string | null;
};
export type ApiJarAction = { workspace: string } & (
  | { action: 'list' | 'clearCookies' }
  | { action: 'removeCookie'; host: string; path: string; key: string }
  | ({ action: 'setCertificates' } & ApiCertificates)
);
export type ApiFiltered = { kind: 'JSONPath' | 'XPath'; count: number; matches: string[] };
/** What a mock server does to every call until it is changed. */
export type ApiMockCondition = {
  delayMs?: number;
  disconnect?: boolean;
  malformed?: boolean;
  status?: number;
  limit?: number;
};
export type ApiMockSetup = {
  requests: ApiRequest[];
  port: number;
  condition: ApiMockCondition;
  /** A command that answers each call before the examples do. It is never saved. */
  handler?: string;
};
export type ApiMockCall = {
  type: 'call';
  sequence: number;
  receivedAt: number;
  method: string;
  path: string;
  example: string | null;
  status: number | null;
  /** The person's own program answered. */
  handler?: boolean;
};
export type ApiCaptureSetup = {
  origin: string;
  minutes: number;
  port: number;
  privateCa?: string;
};
export type ApiCaptured =
  | { type: 'exchange'; status: number; request: ApiRequest }
  | { type: 'outside'; method: string }
  | { type: 'failed'; method: string; reason: string };
export type ApiJsonType = 'object' | 'array' | 'string' | 'number' | 'boolean' | 'null';
export type ApiOutcome = { label: string; passed: boolean; expected: string; actual: string };
/** A proposed test and how it does on the captured response; one from the contract may fail. */
export type ApiSuggestion = {
  check: ApiCheck;
  outcome: ApiOutcome;
  from: 'contract' | 'response';
};
export type ApiSettings = {
  timeoutMs: number;
  followRedirects: boolean;
  maxRedirects: number;
  verifyTls: boolean;
  httpVersion: string;
  connectMs?: number;
  keepMethod?: boolean;
  stripReferer?: boolean;
  noCache?: boolean;
  compression?: boolean;
  proxy?: boolean;
  privateCa?: boolean;
  clientCert?: boolean;
  unixSocket?: boolean;
  cookies?: boolean;
  tls?: string;
};
export type ApiCookie = { key: string; value: string; path: string; enabled: boolean };
export type ApiConnection = {
  origin: string;
  /** One scheme's fields, as `mesa api send` reads them. */
  credentials?: Record<string, string | number | boolean | undefined>;
  proxy?: string;
  privateCa?: string;
  clientCert?: string;
  unixSocket?: string;
  cookies?: ApiCookie[];
};
export type ApiTokenAsk = {
  grant: 'authorizationCode' | 'clientCredentials' | 'password' | 'refreshToken';
  tokenUrl: string;
  clientId: string;
  clientSecret?: string;
  clientInBody?: boolean;
  scope?: string;
  authorizeUrl?: string;
  /** Where the browser returns: `/callback` on a loopback port. */
  callback?: string;
  pkce?: boolean;
  state?: string;
  username?: string;
  password?: string;
  refreshToken?: string;
  attempt: string;
};
export type ApiToken = {
  accessToken: string;
  tokenType: string;
  refreshToken: string | null;
  expiresIn: number | null;
  scope: string | null;
};
export type ApiExchange = {
  originId?: string;
  binary?: boolean;
  incomplete?: boolean;
  method: string;
  route: string;
  inputBytes: number;
  secure: boolean;
  settings: ApiSettings;
  hops: {
    method: string;
    protocol: string;
    status: number;
    cookies: string[];
    timing: { dns: number; connect: number; tls: number; waiting: number; download: number } | null;
  }[];
};
export type ApiResponse = {
  reasonPhrase?: string;
  writeUnconfirmed?: boolean;
  guidance?: string;
  exchange?: ApiExchange;
  status: number;
  elapsedMs: number;
  headers: ApiPair[];
  body: string;
  bytes: number;
  outcomes?: ApiOutcome[];
};
export type ApiImport = Pick<ApiWorkspace, 'collections' | 'environments'> & {
  warnings: string[];
  credentialVariables?: string[];
  sourceKind?: 'Collection' | 'Environment' | 'Globals' | 'Part' | 'Workspace';
  workspaceId?: string;
  resources?: {
    scope: 'collection' | 'folder' | 'request';
    kind: 'Disabled script marker' | 'Script source' | 'Saved example' | 'Authorization';
    status: 'Imported' | 'Preserved inertly' | 'Skipped' | 'Unsupported' | 'Requires access';
  }[];
  references?: {
    kind:
      | 'Collection'
      | 'Environment'
      | 'Globals'
      | 'Monitor'
      | 'Mock'
      | 'Hosted API'
      | 'Workspace';
    status: 'Requires access' | 'Missing' | 'Unsupported' | 'In export' | 'Multiple files';
    file?: number;
    postmanId?: string;
  }[];
  unsupported?: Record<string, number>;
  handoff?: { workspace: string; revision: number; author: string };
};
export type ApiImportMember = { file: string; data?: ApiImport; error?: string };
export type ApiImportAction = 'copy' | 'skip' | 'replace' | 'merge';
type Identity = Pick<ApiRequest, 'id' | 'postmanId'>;
type Inventory = {
  collections: (Identity & {
    name: string;
    variables: Pick<ApiPair, 'key'>[];
    requests: (Identity & Pick<ApiRequest, 'name' | 'folder'>)[];
  })[];
  environments: (Identity & { name: string; variables: Pick<ApiPair, 'key'>[] })[];
};
export type ApiPlanInput = {
  workspace: Inventory;
  incoming: Inventory;
  all?: ApiImportAction;
  choices?: Record<string, ApiImportAction>;
};
/** One difference between a saved collection and a handoff of it. Holds templates, never values. */
export type ApiHandoffChange = {
  id: string;
  /** `headers`: saved headers the handoff lacks. It omits disabled ones, so absence is no proof. */
  subject: 'request' | 'variable' | 'headers';
  kind: 'added' | 'edited' | 'removed' | 'ambiguous' | 'unsupported';
  name: string;
  fields?: (
    | 'method'
    | 'path'
    | 'query'
    | 'headers'
    | 'removedHeaders'
    | 'body'
    | 'authorization'
    | 'capture'
  )[];
  /** Where it changed since the base revision. Absent without one. */
  side?: 'incoming' | 'local' | 'both';
  acceptable: boolean;
  accepted: boolean;
  local?: string;
  incoming?: string;
};
export type ApiReconciled = { changes: ApiHandoffChange[]; collection: ApiCollection };
export type ApiPlanRow = {
  id: string;
  action: ApiImportAction;
  name: string;
  matchKind: 'postmanId' | 'name' | 'batch' | 'ambiguous' | 'backend' | 'new';
  targetId: string | null;
  requestIds: Record<string, string>;
  additions?: { requests: string[]; variables: number[] };
};

/** Detached, unsent checkout requests and their comparison with the branch they left. */
export type ApiDraft = {
  collection: ApiCollection;
  revision: string;
  head: string | null;
  sources: { path: string; revision?: string; deleted: boolean }[];
  owners: Record<string, string>;
  versions: Record<string, string>;
  baselines: Record<
    string,
    {
      body: string;
      headers: string;
      checks: string;
      base: string;
      query: string;
      keys: string[];
      name: string;
      folder: string;
      method: string;
      description: string;
    }
  >;
  compared: string[];
  /** The local server `{{baseUrl}}` stands for, and whether a session of the checkout runs it. */
  server?: { url: string; running: boolean } | null;
  created: number;
  changed: number;
  retired: string[];
  moves?: Record<string, string>;
  warnings: string[];
};
