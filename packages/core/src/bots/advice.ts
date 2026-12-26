// What advisors were asked and said, as `mesa advisor log` gives it (rust/mesa-core/src/bots/advisor/).

/** What an advisor checks of a session that has it; questions it may always be asked. */
export type AdvisorCheck = 'plan' | 'pull-request';

type AdviceRunner = { session: string; bot?: string; agent: string; model?: string };

/** One question, plan or pull request an advisor was asked about. */
export type Advice = {
  id: string;
  /** The advisor's name. */
  advisor: string;
  kind: 'question' | AdvisorCheck;
  project: string;
  /** The question or the plan. */
  text?: string;
  /** The answers the asker offered. */
  options?: string[];
  pr?: number;
  url?: string;
  title?: string;
  state: 'waiting' | 'needs-you' | 'answered' | 'go' | 'change' | 'signed-off' | 'changes';
  reason?: string;
  answer?: string;
  /** What the advisor would answer, when it left it to the person. */
  recommendation?: string;
  /** When the person settled it. */
  person?: string;
  correction?: { text: string; at: string };
  /** Why a person decides, whatever the review says. */
  forced?: string[];
  author: AdviceRunner;
  reviewer?: AdviceRunner;
  at: string;
};
