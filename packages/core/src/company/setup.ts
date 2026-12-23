import type { LibraryHost } from '../library/library.js';
import type { SourceId } from '../sources/sources.js';

/** The parts of a Company setup (CONTEXT.md). */
export type CompanyPartId = 'rules' | 'sharing' | 'sign-in' | 'record' | 'library' | 'server';

/** A step of the guide: the name, a part, the look over, and each message sent. */
export type CompanyStepId = 'company' | CompanyPartId | 'check' | 'macs' | 'people';

export type CompanyStep = {
  id: CompanyStepId;
  title: string;
  /** `locked` until what comes before it is done. */
  state: 'done' | 'to-do' | 'not-now' | 'locked';
  /** What was answered, in a few words, once it is done. */
  answer: string | null;
};

export type CompanyPart = {
  id: CompanyPartId;
  title: string;
  about: string;
  picked: boolean;
  /** Everything it asks for is filled in. */
  done: boolean;
  /** Its answers were tried, and they work. */
  passed: boolean;
  /** By managed key, never a secret. */
  answers: Record<string, unknown>;
  /** What an admin should know of an answer they gave. */
  notes: string[];
};

/** A device management product, with its own words for where the file goes. */
export type CompanyProduct = {
  id: string;
  name: string;
  steps: string[];
  guide: string | null;
  /** It fills in who uses the Mac. */
  namesPeople: boolean;
};

/** `mesa company`: the setup as it stands. */
export type CompanySetup = {
  begun: boolean;
  name: string;
  /** `everyone`, or the team it is for. */
  team: string;
  teams: string[];
  parts: CompanyPart[];
  /** In the order they are asked. */
  steps: CompanyStep[];
  /** Where the library of the setup is, and the page that lets people in there. */
  library: { host: LibraryHost; repository: string; access: string } | null;
  /** What an admin sends: to whoever looks after the Macs, none when those need nothing, and to all. */
  messages: { macs: string | null; people: string; link: string } | null;
  /** Agents ask before they act. */
  ask: boolean;
  /** Every picked part is filled in. */
  ready: boolean;
  /** It locks something, so it needs device management; an invitation alone does not. */
  locks: boolean;
  product: string | null;
  products: CompanyProduct[];
  /** What the file holds that others should not have. */
  secret: string | null;
  /** What of it nobody tried for real. */
  untested: string[];
};

/** A company's own Broker (CONTEXT.md), by which of its parts are set up. */
export type CompanyServer = {
  /** The ticket tools people can connect there. */
  sources: { id: SourceId; label: string }[];
  /** The largest share it takes; none without shared sessions. */
  shareMaxBytes: number | null;
  phone: boolean;
  notifications: boolean;
  feedback: boolean;
};

/** What a try of one part found. */
export type CompanyCheck = {
  part: CompanyPartId;
  passed: true;
  message: string;
  /** What the provider said of who signed in: the domain or tenant their account belongs to. */
  company?: string | null;
  /** Only whether a library's changes need a second person; none when Mesa could not see it. */
  asksApproval?: boolean | null;
  rulesPage?: string | null;
  server?: CompanyServer;
};

/** What a person of the company is told. */
export type CompanyScreen = {
  company: string;
  sets: string[];
  sees: string[];
  hides: string[];
  /** The company collects a record. */
  record: boolean;
  /** They have to sign in. */
  signIn: boolean;
  /** What Continue does on their Mac. */
  will: string[];
  /** What is on already. */
  sends: string | null;
  /** Keys no company's file holds, which each person gives once: `pair` is an access key and its secret. */
  needs: { recordKey: 'one' | 'pair' | null; shareKey: boolean };
};

export type CompanyWelcome =
  | { managed: false; seen: true }
  | (CompanyScreen & {
      managed: true;
      seen: boolean;
    });

export type CompanyFile = {
  path: string;
  secret: string | null;
  /** The record will say who did what. */
  namesPeople: boolean;
  untested: string[];
};
