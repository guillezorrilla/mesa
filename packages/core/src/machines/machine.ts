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
  /** What Mesa made for it at a cloud, when it did. */
  cloud?: CloudMade;
} & CompanyRules;

/** The clouds Mesa makes a machine at. */
export type CloudId = 'google' | 'aws' | 'azure';

export type CloudPart = 'network' | 'create' | 'connect' | 'install';

/** A machine Mesa made at a cloud; `at` is the part that comes next while it is not finished. */
export type CloudMade = {
  id: CloudId;
  account: string;
  project: string;
  zone: string;
  at?: CloudPart;
  /** What the cloud does now, while Mesa makes or deletes it. */
  now?: string;
};

type Named = { id: string; name: string };

/** Where `mesa machines create` stands: what comes next, what it asks, or what stopped it. */
export type CloudStand = {
  at: 'sign-in' | 'billing' | 'choose' | CloudPart | 'done';
  message: string;
  /** What stopped it, by its id, such as `no-billing` or `place-full`. */
  why?: string;
  /** The page at the cloud that mends it. */
  link?: CloudLink;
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

export type CloudLink = { label: string; url: string };

/** What `mesa machines delete` said: what is lost before the yes, then whether it is gone at the cloud. */
export type CloudDeleted = {
  name: string;
  state: 'asks' | 'gone' | 'unsure';
  message: string;
  why?: string;
  link?: CloudLink;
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
 * `link`: where one that goes on costing is at its cloud.
 */
export type MachineRemoved = Machine & { keyLeft?: true; link?: CloudLink };

export type SetupStepId =
  | 'mesa'
  | 'tools'
  | 'stay'
  | 'vault'
  | 'restart'
  | 'claude'
  | 'antigravity'
  | 'codex'
  /** Whether agents may run in the projects' folders without asking first. */
  | 'trust'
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
  /** An agent that is signed in, and still has questions of its own for the person. */
  asks: boolean;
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

/** One line of a sign-in on a machine, an agent's or a code host's (`mesa machines sign-in|code --json`). */
export type SignInLine =
  | { type: 'installing' | 'checking' }
  /** The answer is not taken; a token lacks the permission `lacks`, or all of them (`scopes`), where it is that. */
  | { type: 'again'; lacks?: string | null }
  /** The page this Mac opened; its `code` is typed there, and with none the page gives one to paste. */
  | { type: 'page'; url: string; code: string | null }
  /** The page where the person makes a token that may do `scopes`, each for one of `uses`; it is given back
   *  after their email and a space. */
  | { type: 'token'; url: string; scopes: string[]; uses: string[] }
  /** One of `names` is to be given back. */
  | { type: 'choose'; names: string[] }
  | { type: 'end'; ok: boolean; reason: string | null };

/** A project of a machine, and whether git there gets to it. */
export type CodeProject = {
  name: string;
  host: string;
  /** The name of an SSH config its remote has for the host. */
  alias: string | null;
  /** The account it uses, where the machine has more than one. */
  account?: string | null;
  ok: boolean;
  why:
    | 'not-signed-in'
    | 'ended'
    | 'no-access'
    /** Git has a key, an address or a rule of its own for it, which does not work. */
    | 'own-way'
    | 'alias'
    | 'no-button'
    | 'no-answer'
    | null;
  /** The host `alias` is for on this Mac, when the machine does not know it. */
  aliasOf?: string | null;
};

/** A GitHub account on a machine; gh uses the `active` one outside a project's folder, and Mesa signs out one it `made`. */
export type CodeAccount = { name: string; active: boolean; ended: boolean; made: boolean };

/** Where a machine's projects have their code; one with no `id` has no sign-in in Mesa. */
export type CodeHost = {
  name: string;
  host: string;
  projects: CodeProject[];
} & (
  | { id: null; state: 'no-button' }
  | {
      id: 'github' | 'bitbucket';
      state: 'signed-in' | 'ended' | 'unfinished' | 'not-signed-in' | 'unknown';
      account: string | null;
      /** Each of GitHub's. */
      accounts: CodeAccount[];
      /** Whether the Atlassian login beside Bitbucket's token is there; null where it is no extra. */
      extra: boolean | null;
      /** Its program is on the machine. */
      installed: boolean;
      /** What the person agrees to before the program is downloaded. */
      terms: { name: string; url: string }[];
      /** Where the access is limited or taken back. */
      manage: string;
      /** The login, to run by hand there. */
      command: string;
      /** What installs its program, to run by hand there. */
      install: string;
    }
);

export type CommitName = { name: string | null; email: string | null };

/** What a machine's projects need of their hosts (`mesa machines code`). */
export type MachineCode = {
  machine: string;
  /** What opens a terminal on it. */
  terminal: string;
  hosts: CodeHost[];
  /** What git there puts on commits. */
  identity: CommitName;
  /** What this Mac's git does. */
  identityHere: CommitName;
  /** The bots and Automations whose project git there cannot get on with. */
  waits: { kind: 'bot' | 'automation'; name: string; project: string; host: string; on: boolean }[];
};

/** On a company's Mac: its rules stop there, and that is said wherever a machine is. */
type CompanyRules = { companyRules?: 'not_applied'; company?: string };

export type MachineList = { machines: Machine[]; version: string } & CompanyRules;

export type MachineTest = Machine & {
  ok: boolean;
  /** What failed first, none when all is right. */
  step: 'ssh' | 'host' | 'mesa' | 'version' | null;
  message: string;
};
