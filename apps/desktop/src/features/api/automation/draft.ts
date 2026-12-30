import type { ApiFlowStep, ApiMockExample, ApiMonitorSettings } from '@mesa/core/browser';

/** Rows keep an id while they are edited. It is never saved. */
export type ExampleDraft = Omit<ApiMockExample, 'body' | 'status'> & {
  id: string;
  status: string;
  body: string;
};
export type StepDraft = ApiFlowStep & { id: string };
export type AutomationDraft = Omit<ApiMonitorSettings, 'seconds' | 'example' | 'examples'> & {
  seconds: string;
  keepRuns: number;
  example: string;
  examples: ExampleDraft[];
  steps: StepDraft[];
};

export const MAX_ROWS = 8;

export const newExample = (target?: Pick<ExampleDraft, 'method' | 'path'>): ExampleDraft => ({
  id: crypto.randomUUID(),
  method: 'GET',
  path: '/',
  status: '200',
  body: '{}',
  ...target,
});

export const draftOf = (saved: ApiMonitorSettings): AutomationDraft => ({
  seconds: String(saved.seconds),
  retries: saved.retries,
  keepRuns: saved.keepRuns ?? 50,
  route: saved.route,
  flow: saved.flow,
  example: JSON.stringify(saved.example, null, 2),
  examples: (saved.examples ?? []).map((example, i) => ({
    ...example,
    id: String(i),
    status: String(example.status),
    body: JSON.stringify(example.body, null, 2),
  })),
  steps: (saved.flow.steps ?? []).map((step, i) => ({ ...step, id: String(i) })),
});

/** The settings to save, or what to correct first. Mesa checks the paths and the limits. */
export function settingsOf(draft: AutomationDraft): ApiMonitorSettings | string {
  let example: ApiMonitorSettings['example'];
  try {
    const { ok, failFirst = 0 } = JSON.parse(draft.example);
    if (typeof ok !== 'boolean' || !Number.isInteger(failFirst)) throw Error();
    example = { ok, failFirst };
  } catch {
    return 'Use a JSON object with boolean ok and optional integer failFirst.';
  }
  const examples: ApiMockExample[] = [];
  for (const { id, body, status, ...row } of draft.examples) {
    const name = `Example ${examples.length + 1}`;
    if (!/^[2-5]\d\d$/.test(status)) return `${name} needs a status from 200 to 599.`;
    try {
      examples.push({ ...row, status: Number(status), body: JSON.parse(body) });
    } catch {
      return `${name} needs a JSON body.`;
    }
  }
  return {
    seconds: Number(draft.seconds),
    retries: draft.retries,
    keepRuns: draft.keepRuns,
    route: draft.route,
    example,
    examples,
    flow: { ...draft.flow, steps: draft.steps.map(({ id, ...step }) => step) },
  };
}
