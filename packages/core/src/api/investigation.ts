import type { ApiRequest, ApiResponse } from './library.js';

/** What an agent is asked about an exchange (`mesa api investigate`). */
export type ApiAskKind = 'ask' | 'investigate' | 'tests';
export type ApiAsk = {
  /** `fix` starts a session that changes the code; the others only read. */
  kind: ApiAskKind | 'fix';
  question?: string;
  /** What an earlier answer found, for the session that fixes it. */
  answer?: string;
  /** Previously sent in this conversation. Only exact sanitized matches are omitted. */
  known?: ApiAttachment[];
  knownRevision?: string;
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
/** A repository test on the request's route. Mesa found it and did not run it. */
export type ApiTestReference = {
  path: string;
  line: number;
  status: number | null;
  /** It is skipped or expected to fail, so it covers nothing. */
  skipped?: boolean;
};
/** One status the contract, a check or the response names. */
export type ApiCase = {
  status: number;
  name: string;
  /** The matched test that asserts it; null leaves its coverage unknown. */
  test: ApiTestReference | null;
  /** The skipped test that would assert it. */
  skipped?: ApiTestReference;
  /** Whether its status check passed on the captured response; null when it did not run there. */
  check: boolean | null;
  /** The behavior to verify when no test asserts it. */
  gap: string | null;
};
export type ApiAsked = {
  attachments: ApiAttachment[];
  coverage?: {
    /** Resolved local root, excluded from the agent prompt. */
    checkout?: string;
    matches: ApiTestReference[];
    cases: ApiCase[];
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
