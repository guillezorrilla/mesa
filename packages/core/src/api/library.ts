/** Profile-local definitions. Exchanges are deliberately separate from the saved library. */
export type ApiLibrary = { revision: number; activeWorkspace?: string; workspaces: ApiWorkspace[] };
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
export type ApiEnvironment = { id: string; name: string; variables: ApiPair[] };
export type ApiAuthScheme = 'basic' | 'digest' | 'ntlm' | 'awsSigV4';
export type ApiAuthorization = Record<string, ApiPair | ApiAuthScheme | 'none'>;
export type ApiCollection = {
  id: string;
  name: string;
  source?: { project: string; checkout?: string; session: string; file: string };
  description: string;
  variables: ApiPair[];
  requests: ApiRequest[];
  authorization?: ApiAuthorization;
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
  | { kind: 'MQTT'; topic: string; expected: string }
  | { kind: 'WebSocket'; expected: string }
  | { kind: 'gRPC'; schema: string; method: string }
  | { kind: 'GraphQL'; schema: string; operationName: string; variables: string }
  | { kind: 'SOAP'; action: string }
  | { kind: 'SSE'; lastEventId: string; eventName: string };
export type ApiQuery = { name: string; body: string; variables: Record<string, null> };
export type ApiEvent =
  | { type: 'connected' }
  | { type: 'closed'; code: number | null }
  | { type: 'grpc'; code: number; headers: string[]; trailers: string[] }
  | {
      type: 'message';
      sequence: number;
      direction: 'Sent' | 'Received';
      data: unknown;
      matches: boolean;
    }
  | { type: 'status'; status: number; contentType: string }
  | { type: 'graphql'; data: unknown; errors: unknown[] | null }
  | { type: 'soap'; xml: string; fault: boolean }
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
/** Send-only bytes. A multipart index counts disabled rows too. */
export type ApiUpload = { index?: number; key?: string; name: string; base64: string };
export type ApiRequest = {
  client?: ApiProtocol;
  id: string;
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
  requiresScript?: boolean;
  runnerHooks?: {
    input?: { name: string; source: string } | null;
    output?: { name: string; source: string } | null;
    waitMs?: number;
    showStatus?: boolean;
    blocked?: 'script' | 'package' | 'completion' | 'visualizer' | null;
  };
};
export type ApiCheck =
  | { kind: 'status'; value: number }
  | { kind: 'withinMs'; value: number }
  | { kind: 'jsonPointer'; value: string }
  /** An empty `equals` accepts any value. */
  | { kind: 'header'; value: { name: string; equals: string } }
  | { kind: 'jsonType'; value: { pointer: string; type: ApiJsonType } }
  /** `equals` is JSON text, since parsing would round a large ID. */
  | { kind: 'jsonEquals'; value: { pointer: string; equals: string } };
export type ApiJsonType = 'object' | 'array' | 'string' | 'number' | 'boolean' | 'null';
export type ApiOutcome = { label: string; passed: boolean; expected: string; actual: string };
export type ApiSuggestion = { check: ApiCheck; outcome: ApiOutcome };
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
  cookies?: boolean;
  tls?: string;
};
export type ApiCookie = { key: string; value: string; path: string; enabled: boolean };
export type ApiConnection = {
  origin: string;
  credentials?:
    | { username: string; password: string }
    | {
        accessKey: string;
        secretKey: string;
        region: string;
        service: string;
        sessionToken?: string;
      };
  proxy?: string;
  privateCa?: string;
  clientCert?: string;
  cookies?: ApiCookie[];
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
  handoff?: { workspace: string; revision: number; author: string };
};
