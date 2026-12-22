import type { BotFile } from '../bots/records.js';
import type { JoinedLibrary, LibraryFileChange, ProposalStands } from './library.js';

/** A bot of the Company library, as `mesa library bots` lists it. */
export type CompanyBot = {
  name: string;
  suggested: boolean;
  /** Why its file does not read here; then nothing else is said of it. */
  problem?: string;
  purpose?: string;
  /** Its rules and check-ins, each with when it would run. */
  wakes?: { name: string; when: string }[];
  skills?: string[];
  /** The avatar it would get here. */
  avatar: string;
  /** This Mac's bots that came from it, by name. */
  installed: string[];
};

export type CompanyBots = {
  company: string;
  bots: CompanyBot[];
  /** The pull requests of this person's bots. */
  sent: { bot: string; number: number; stands: ProposalStands | null; url: string | null }[];
};

/** All of a company bot before it is installed; `id` names exactly this text. */
export type CompanyBotLook = {
  name: string;
  company: string;
  wakes?: { name: string; when: string }[];
  contents: BotFile;
  /** What this Mac has no use for. */
  skipped: string[];
  /** Why it cannot be installed under this name. */
  refused: string | null;
  id: string;
};

/** One part of a bot that the company changed, in words; `id` names exactly these texts. */
export type BotImprovement = {
  id: string;
  part: string;
  title: string;
  yours: string | null;
  theirs: string | null;
  /** What a new rule would ask the bot. */
  asks: string | null;
  /** This Mesa can put it in. */
  known: boolean;
};

/** What the company improved in a bot of this Mac. */
export type BotImprovements = {
  bot: string;
  item: string;
  company: string;
  /** The company took it out of its library; the bot stays. */
  gone: boolean;
  /** Why the change could not be put in yet. */
  problem: string | null;
  version: JoinedLibrary['version'] | null;
  at: string | null;
  /** What changed by itself. */
  changed: string[];
  /** The person's own, kept over the company's newer one. */
  kept: BotImprovement[];
  /** What waits for the person's yes. */
  waits: BotImprovement[];
};

/** What would leave this Mac with the picked parts; `id` names exactly these files. */
export type BotProposalLook = {
  bot: string;
  item: string;
  company: string;
  new: boolean;
  parts: {
    part: string;
    title: string;
    /** The library has a newer text than the one this bot was given. */
    newer: boolean;
    yours: string | null;
    theirs: string | null;
  }[];
  lessons: string[];
  files: LibraryFileChange[];
  id: string;
};
