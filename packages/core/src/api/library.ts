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
export type ApiEnvironment = { id: string; postmanId?: string; name: string; variables: ApiPair[] };
export type ApiCollection = {
  id: string;
  postmanId?: string;
  name: string;
  source?: { project: string; checkout?: string; session: string; file: string };
  description: string;
  variables: ApiPair[];
  requests: ApiRequest[];
  authorization?: Record<string, ApiPair>;
  origin?: {
    checkout?: string;
    project: string;
    session: string;
    file: string;
    head: string | null;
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
export type ApiRequest = {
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
  auth?: 'inherit' | 'blocked';
  checks?: ApiCheck[];
};
export type ApiCheck =
  | { kind: 'status' | 'withinMs'; value: number }
  | { kind: 'jsonPointer'; value: string };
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
  proxy?: string;
  privateCa?: string;
  clientCert?: string;
  cookies?: ApiCookie[];
};
export type ApiExchange = {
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
  outcomes?: { label: string; passed: boolean }[];
};
export type ApiImport = Pick<ApiWorkspace, 'collections' | 'environments'> & {
  warnings: string[];
  unsupported?: Record<string, number>;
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
export type ApiPlanRow = {
  id: string;
  action: ApiImportAction;
  name: string;
  matchKind: 'postmanId' | 'name' | 'batch' | 'ambiguous' | 'backend' | 'new';
  targetId: string | null;
  requestIds: Record<string, string>;
  additions?: { requests: string[]; variables: number[] };
};

/** Detached, unsent checkout requests and their comparison with HEAD. */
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
  created: number;
  changed: number;
  retired: string[];
  warnings: string[];
};
