/** The longest feedback the broker takes, after trimming (ADR-0025): the broker's MESSAGE_MAX. */
export const FEEDBACK_MAX = 5000;

export type FeedbackInput = {
  message: string;
  /** Where it was written: the app screen's kind; `cli` when not given. */
  from?: string;
};
