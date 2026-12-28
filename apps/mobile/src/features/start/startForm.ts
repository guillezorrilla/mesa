import {
  AGENT_LABELS,
  AGENT_NAMES,
  agentLabel,
  type Place,
  type StartCall,
  type StartResult,
} from '@mesa/core/phone';

// The start form's pure rules: what a choice means, what the launch line says, and the call it
// becomes. `agent` and `after` use 'default' and 'none' for no choice, so the pickers can name them.

export type StartForm = {
  project?: string;
  agent: 'default' | (typeof AGENT_NAMES)[number];
  place: Place;
  /** With a new worktree: its branch; blank lets Mesa name one. */
  branch: string;
  /** With an existing worktree: its path. */
  checkout?: string;
  /** The session it waits for, by id, and its title for the launch line. */
  after: string;
  afterTitle?: string;
};

export const NEW_FORM: StartForm = {
  agent: 'default',
  place: 'checkout',
  branch: '',
  after: 'none',
};

export const AGENT_CHOICES = [
  { value: 'default', label: 'Project default' } as const,
  ...AGENT_NAMES.map((value) => ({ value, label: AGENT_LABELS[value] })),
];

export const PLACE_CHOICES = [
  { value: 'checkout', label: 'Checkout' },
  { value: 'worktree', label: 'New worktree' },
  { value: 'existing', label: 'Existing worktree' },
] as const;

const agentName = (agent: StartForm['agent']) =>
  agent === 'default' ? "the project's agent" : agentLabel(agent);

/** The last part of a path, as a worktree is named. */
const folder = (path: string) => path.slice(path.lastIndexOf('/') + 1);

function placeWords(form: StartForm) {
  if (form.place === 'worktree')
    return form.branch.trim() ? `a worktree on ${form.branch.trim()}` : 'a new worktree';
  if (form.place === 'existing')
    return form.checkout ? `worktree ${folder(form.checkout)}` : 'a worktree you pick';
  return 'the checkout';
}

/**
 * The start in one line, as the bar and the confirmation say it: Claude Code on lantern-cove,
 * in a new worktree, after Login fix.
 */
export function launchLine(form: StartForm) {
  const on = form.project ? ` on ${form.project}` : '';
  const after = form.after !== 'none' ? `, after ${form.afterTitle ?? form.after}` : '';
  const line = `${agentName(form.agent)}${on}, in ${placeWords(form)}${after}`;
  return line.charAt(0).toUpperCase() + line.slice(1);
}

/** Whether the form can start: a project, a goal or a ticket, and a worktree when it asks for one. */
export const canStart = (form: StartForm, goal: string, from?: string) =>
  Boolean(form.project) &&
  Boolean(goal.trim() || from) &&
  (form.place !== 'existing' || Boolean(form.checkout));

/** The `start` call the form makes, with only the choices its place uses. */
export function startCall(form: StartForm, goal: string, from?: string, yes = false): StartCall {
  return {
    method: 'start',
    project: form.project ?? '',
    goal: goal.trim(),
    place: form.place,
    ...(form.agent !== 'default' ? { agent: form.agent } : {}),
    ...(form.place === 'worktree' && form.branch.trim() ? { branch: form.branch.trim() } : {}),
    ...(form.place === 'existing' && form.checkout ? { checkout: form.checkout } : {}),
    ...(form.after !== 'none' ? { after: form.after } : {}),
    ...(from ? { from } : {}),
    ...(yes ? { yes } : {}),
  };
}

/** Whether two starts ask the same, `yes` aside: a guardrail note holds only for its own start. */
export const sameStart = (a: StartCall, b: StartCall) =>
  JSON.stringify({ ...a, yes: false }) === JSON.stringify({ ...b, yes: false });

/** Why the guardrail stopped a start; none once started. */
export function startNoteText(result: StartResult): string | undefined {
  if (result.status === 'started') return undefined;
  const why = result.reason ?? 'no reason given';
  if (result.status === 'ask') return `The guardrail asks first: ${why}.`;
  return `The guardrail blocked it: ${why}. Nothing was started.`;
}
