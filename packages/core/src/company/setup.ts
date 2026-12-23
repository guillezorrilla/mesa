/** The parts of a Company setup (CONTEXT.md). */
export type CompanyPartId = 'rules' | 'sharing' | 'sign-in' | 'record' | 'library';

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

/** What a try of one part found. */
export type CompanyCheck = {
  part: CompanyPartId;
  passed: true;
  message: string;
  /** Only whether a library's changes need a second person; none when Mesa could not see it. */
  asksApproval?: boolean | null;
  rulesPage?: string | null;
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
