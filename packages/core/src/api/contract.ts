import type { ApiCollection, ApiRequest } from './library.js';

export type ApiContractInput = {
  repository: string;
  spec: string;
  base: string;
  target?: string;
  native?: string;
  operation?: string;
  method?: string;
  collection?: Pick<ApiRequest, 'method' | 'url'>[];
  action:
    | 'review'
    | 'draft'
    | 'append'
    | 'export'
    | 'exportHtml'
    | 'exportSdk'
    | 'exportCli'
    | 'createRequest'
    | 'changeMethod';
  snapshot?: string;
  selected?: string[];
};

export type ApiContractReview = {
  base: string;
  target: string | null;
  snapshot: string;
  files: number;
  changed: boolean;
  breaking: string[];
  added: string[];
  lint: string[];
  comparison: { missing: string[]; unmatched: number } | null;
  operations: string[];
  docs: string;
  html: string;
  sdk: string;
  cli: string;
  templates: Record<string, string>;
  sources: Record<string, string>;
  exported: string | null;
  draft: ApiCollection | null;
};
