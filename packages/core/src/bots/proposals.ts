// A bot's proposals as `mesa bots proposals` gives them (rust/mesa-core/src/bots/proposals/).

export type ProposalKind =
  | 'goal'
  | 'milestones'
  | 'check-ins'
  | 'heartbeat'
  | 'model'
  | 'permission-mode'
  | 'skills'
  | 'rule'
  | 'rename'
  | 'new-bot';

/** A change a bot asks the person for: `from` is what the record held, `to` what it would. */
export type BotProposal = {
  id: string;
  bot: string;
  kind: ProposalKind;
  from: unknown;
  to: unknown;
  /** It lets the bot do more unasked, so applying it needs the person's yes. */
  widens: boolean;
  reason: string;
  at: string;
  expiresAt: string;
  state: 'open' | 'applied' | 'declined' | 'expired' | 'undone';
  answeredAt?: string;
  summary: string;
  /** A milestones proposal's goal, by its text. */
  goalText?: string;
  /** An open one whose `from` the record no longer holds. */
  stale?: boolean;
};
