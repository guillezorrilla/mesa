/** Mesa on another computer, as this Mac knows it (`mesa machines`, CONTEXT.md, Machine). */
export type Machine = {
  name: string;
  /** Its name in the person's SSH config; none for one that Mesa has a key of its own for. */
  alias?: string;
  /** Where that one is: `user@address`, with its port when it is not 22. */
  address?: string;
  /** The profile there. */
  profile: string;
  /** This Mac's copy of its vault, when it keeps one. */
  copy?: VaultCopy;
  /** What Mesa made for it at Google, when it did. */
  google?: GoogleMade;
} & CompanyRules;

export type GooglePart = 'network' | 'create' | 'connect' | 'install';

/** A machine Mesa made at Google; `at` is the part that comes next while it is not finished. */
export type GoogleMade = { account: string; project: string; zone: string; at?: GooglePart };

type Named = { id: string; name: string };

/** Where `mesa machines create google` stands: what comes next, what it asks, or what stopped it. */
export type GoogleStand = {
  at: 'sign-in' | 'billing' | 'choose' | GooglePart | 'done';
  message: string;
  /** What stopped it, by its id, such as `no-billing` or `place-full`. */
  why?: string;
  /** The page at Google that mends it. */
  link?: GoogleLink;
  account?: string;
  name?: string;
  places?: { zone: string; name: string }[];
  billing?: Named[];
  projects?: Named[];
  /** A yes to rules of others that reach SSH there, or to the `fingerprint`. */
  needs?: 'open' | 'yes';
  fingerprint?: string;
  /** Whether something that costs is there after it stopped. */
  machine?: 'none' | 'there' | 'unknown';
} & CompanyRules;

export type GoogleLink = { label: string; url: string };

/** What `mesa machines delete` said: what is lost before the yes, then whether it is gone at Google. */
export type GoogleDeleted = {
  name: string;
  state: 'asks' | 'gone' | 'unsure';
  message: string;
  why?: string;
  link?: GoogleLink;
};

/** The copy for reading of a machine's vault, and how it stands (`mesa machines vault sync`). */
export type VaultCopy = {
  folder: string;
  /** When it was last the same as the vault there; none before the first time. */
  at: string | null;
  head: string | null;
  /** Changed or made here, which stopped it. */
  files: string[];
  /** Another reason it stands still. */
  why: string | null;
};

/** Where `mesa machines connect` stands: what it stopped at, and what it asks of the person. */
export type MachineConnect = {
  name: string;
  to: string;
  at: 'reach' | 'trust' | 'sign-in' | 'install' | 'check' | 'done';
  message: string;
  /** A yes to its `fingerprint`, the password there, or a yes to the `command` that installs Mesa. */
  needs?: 'yes' | 'password' | 'install';
  fingerprint?: string;
  command?: string;
  /** What failed, by its id, such as `no-answer` or `wrong-password`. */
  why?: string;
} & CompanyRules;

/**
 * What was taken off the list; `keyLeft`: the line of Mesa's key could not be taken out there.
 * `link`: where one that goes on costing is at Google.
 */
export type MachineRemoved = Machine & { keyLeft?: true; link?: GoogleLink };

export type SetupStepId =
  | 'mesa'
  | 'tools'
  | 'stay'
  | 'vault'
  | 'restart'
  | 'claude'
  | 'antigravity'
  | 'codex'
  | 'project'
  | 'copy'
  | 'phone';

export type SetupStep = {
  id: SetupStepId;
  title: string;
  /** As the machine shows it; `waits` is for a step before it. */
  state: 'done' | 'todo' | 'waits' | 'skipped';
  line: string;
  /** What a person runs in a terminal on the machine. */
  commands: string[];
  canSkip: boolean;
  /** Whether the machine is not ready without it: not the phone, nor an agent beside a signed-in one. */
  needed: boolean;
};

/** What a machine still needs (`mesa machines setup`). */
export type MachineSetup = {
  name: string;
  /** What goes before a quoted command to run it there from a terminal on this Mac. */
  terminal: string;
  /** How many steps are still needed. */
  left: number;
  steps: SetupStep[];
};

/** One line of an agent's sign-in on a machine (`mesa machines sign-in --json`). */
export type SignInLine =
  | { type: 'installing' | 'again' | 'checking' }
  /** The page this Mac opened; its `code` is typed there, and with none the page gives one to paste. */
  | { type: 'page'; url: string; code: string | null }
  | { type: 'end'; ok: boolean; reason: string | null };

/** On a company's Mac: its rules stop there, and that is said wherever a machine is. */
type CompanyRules = { companyRules?: 'not_applied'; company?: string };

export type MachineList = { machines: Machine[]; version: string } & CompanyRules;

export type MachineTest = Machine & {
  ok: boolean;
  /** What failed first, none when all is right. */
  step: 'ssh' | 'host' | 'mesa' | 'version' | null;
  message: string;
};
