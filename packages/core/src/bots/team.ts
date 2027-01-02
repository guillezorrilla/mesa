import type { Agent } from '../agents/names.js';

/** A bot of a team that is planned or made (`mesa bots team create`). */
export type TeamMember = {
  role: 'lead' | 'developer' | 'reviewer' | 'tester' | 'designer';
  name: string;
  /** What the role does, in a few words. */
  does: string;
  avatar: string;
  agent: Agent;
  /** Why it cannot be made; the fields after it are missing then. */
  problem?: string;
  /** Null for its agent's own default. */
  model?: string | null;
  permissionMode?: string;
  maxWorkers?: number;
  /** Its part of a split budget. */
  budgetUsdPerWeek?: number | null;
  /** What bots like it cost in the last 7 days, on average; null when that is not known. */
  expectedUsdPerWeek?: number | null;
};

export type BotTeam = {
  made: boolean;
  /** Its group's, once made. */
  id?: string;
  name: string;
  members: TeamMember[];
  sharedBudgetUsdPerWeek: number | null;
  expectedUsdPerWeek: number | null;
  warning?: string;
};
