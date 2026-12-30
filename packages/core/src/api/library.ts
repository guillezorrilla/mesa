/** Profile-local definitions. Exchanges are deliberately separate from the saved library. */
export type ApiLibrary = { revision: number; activeWorkspace?: string; workspaces: ApiWorkspace[] };
export type ApiWorkspace = {
  id: string;
  name: string;
  archived?: boolean;
  view?: { current?: string; activeEnv?: string; tabs?: string[] };
  collections: ApiCollection[];
  environments: ApiEnvironment[];
};
export type ApiEnvironment = { id: string; name: string; variables: ApiPair[] };
export type ApiCollection = {
  id: string;
  name: string;
  source?: { project: string; checkout?: string; session: string; file: string };
  description: string;
  variables: ApiPair[];
  requests: ApiRequest[];
};
export type ApiPair = { key: string; value: string; enabled: boolean; description: string };
export type ApiRequest = {
  id: string;
  name: string;
  folder: string;
  method: string;
  url: string;
  headers: ApiPair[];
  body: string;
  description: string;
  settings: ApiSettings;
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
};
export type ApiResponse = {
  status: number;
  elapsedMs: number;
  headers: ApiPair[];
  body: string;
  bytes: number;
  outcomes?: { label: string; passed: boolean }[];
};
export type ApiImport = Pick<ApiWorkspace, 'collections' | 'environments'> & { warnings: string[] };
