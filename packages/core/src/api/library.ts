/** Profile-local definitions. Exchanges are deliberately separate from the saved library. */
export type ApiLibrary = { revision: number; workspaces: ApiWorkspace[] };
export type ApiWorkspace = {
  id: string;
  name: string;
  collections: ApiCollection[];
  environments: ApiEnvironment[];
};
export type ApiEnvironment = { id: string; name: string; variables: ApiPair[] };
export type ApiCollection = {
  id: string;
  name: string;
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
};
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
};
export type ApiImport = Pick<ApiWorkspace, 'collections' | 'environments'> & { warnings: string[] };
