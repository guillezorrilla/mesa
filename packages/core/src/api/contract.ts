import type { ApiCollection, ApiRequest } from './library.js';

export type ApiContractInput = {
  repository: string;
  spec: string;
  base: string;
  target?: string;
  collection?: Pick<ApiRequest, 'method' | 'url'>[];
  action: 'review' | 'draft' | 'append' | 'export';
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
  sdk: string;
  exported: string | null;
  draft: ApiCollection | null;
};
