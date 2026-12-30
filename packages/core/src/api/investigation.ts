import type { ApiRequest, ApiResponse } from './library.js';

/** What an agent is asked about an exchange (`mesa api investigate`). */
export type ApiAskKind = 'ask' | 'investigate' | 'tests';
export type ApiAsk = {
  kind: ApiAskKind;
  question?: string;
  /** Previously sent in this conversation. Only exact sanitized matches are omitted. */
  known?: ApiAttachment[];
  /** The linked OpenAPI file inside the selected checkout. */
  contract?: string;
  request?: ApiRequest;
  /** The safe projection of a previous send when the draft has since changed. */
  sent?: { method: string; route?: string; inputBytes?: number };
  response?: ApiResponse;
  error?: string;
};
/** One sanitized part of the message, exactly as the agent reads it. */
export type ApiAttachment = { kind: 'request' | 'response' | 'project'; text: string };
export type ApiAsked = {
  attachments: ApiAttachment[];
  coverage?: {
    /** Resolved local root, excluded from the agent prompt. */
    checkout?: string;
    matches: { path: string; line: number; status: number | null }[];
    gaps: string[];
  } | null;
  /** What the outcome points at; null for a success with no tests, or with no outcome. */
  finding: { kind: string; title: string } | null;
  suggestion: string;
  /** The commit, `+`, and `clean` or a print of its uncommitted changes. */
  revision: string | null;
  /** The whole message; null without a question. */
  prompt: string | null;
};
/** What a reply proposes (`mesa api proposal`); `stale` when the code moved since the question. */
export type ApiProposal =
  | { kind: 'none' | 'stale' }
  | { kind: 'fix'; task: string }
  | {
      kind: 'request';
      changes: {
        in: 'body' | 'query' | 'header';
        at: string;
        before: string | null;
        after: string | null;
      }[];
      request: ApiRequest;
    };
