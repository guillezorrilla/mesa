/** How a pull request of this person stands at the host. */
export type ProposalStands = 'open' | 'approved' | 'changes' | 'merged' | 'closed';

/** Where a library's repository is. */
export type LibraryHost = 'GitHub' | 'Bitbucket';

/** A person's own copy of a company Skill (CONTEXT.md, Own copy). */
export type OwnCopy = {
  name: string;
  /** Whether this Mac uses it in place of the library's. */
  used: boolean;
  /** It says something its person did not put in use, as a session's text: to be read first. */
  unread: boolean;
  /** The number of the pull request it was sent as. */
  sent: number | null;
  stands: ProposalStands | null;
  url: string | null;
  /** The library's text changed after it was made. */
  behind: boolean;
  /** The library has no Skill of this name. */
  new: boolean;
  path: string;
};

/** What the company's Managed config decides of a profile's library. */
export type LibraryDecided = {
  /** That there is none, or which one this profile or another of the Mac is in. */
  company?: 'off' | 'this-profile' | 'other-profile';
  /** Why this profile is not in the library its company names yet. */
  waiting?: string;
};

/** A pull request that makes a repository the library, which its team has to merge first. */
export type AskedAdoption = {
  url: string;
  repository: string;
  host: LibraryHost;
  number: number;
  page: string;
  /** The Skills it leaves out, with why. */
  leavesOut: { name: string; why: string }[];
};

/** The Company library of the profile (CONTEXT.md), as `mesa library status` answers. */
export type CompanyLibrary =
  | ({ joined: false; asked?: AskedAdoption } & LibraryDecided)
  | (LibraryDecided & {
      joined: true;
      name: string;
      url: string;
      host: LibraryHost;
      /** The repository's name with its owner, as the host shows it. */
      repository: string | null;
      /** The first version's commit id, which this Mac was given. */
      start: string;
      /** Who approves its changes: the host's own rules, or people who sign. */
      way: 'pull-requests' | 'signed';
      /** This person started it. */
      started: boolean;
      /** Whether the host asks for an approval; only whoever started it is told. */
      asksApproval: boolean | null;
      /** What a person sets at the host so that every change needs an approval. */
      approvalRule: string;
      /** Where the host's rules for the main branch are set. */
      rulesPage: string | null;
      joinedAt: string;
      version: {
        number: number;
        commit: string;
        title: string;
        /** Empty when the approver took something back alone. */
        author: string;
        /** None when the host names nobody, and for the first version. */
        approver: string | null;
        /** The page of its pull request. */
        url: string | null;
      };
      skills: { name: string; on: boolean }[];
      drafts: OwnCopy[];
      off: string[];
      /** The number of the last change of roles this Mac took. */
      roles: number;
      /** What came after the good version and this Mac refused; `merge` is the newest one at the host. */
      refused: { kind: 'version' | 'roles' | 'merge'; number: number; why: string }[];
      checkedAt: string;
      /** Why the last look could not reach the repository. */
      problem?: string;
      /** Pull requests left out of the last read. */
      missing?: string;
    });

/** A library this profile is in. */
export type JoinedLibrary = Extract<CompanyLibrary, { joined: true }>;

/** One file of a change, each line kept, taken out or put in. */
export type LibraryFileChange = {
  path: string;
  kind: 'new' | 'gone' | 'changed';
  /** It can be run after the change, and could before. */
  program: boolean;
  wasProgram: boolean;
  rows?: { kind: 'context' | 'add' | 'del' | 'note'; hidden: boolean; text: string }[];
  /** Its size, when it is no text. */
  bytes?: number;
};

/** An own copy beside the library's text; `id` names exactly what is shown. */
export type OwnCopyDiff = OwnCopy & { id: string; files: LibraryFileChange[] };

export type LibraryVersion = {
  version: number;
  title: string;
  author: string;
  approver: string | null;
  url?: string | null;
  at: string | null;
};

/** What an invitation leads to, before and after joining. */
export type LibraryInvitation = {
  joined: boolean;
  missing?: string;
  name: string;
  repository: string;
  way: 'pull-requests' | 'signed';
  owner: string | null;
  skills: string[];
  /** What joining allows, in one sentence. */
  means: string;
  /** Who the invitation says it is from, which nobody checked. */
  from: string | null;
  /** The library this Mac is in, when the invitation says where it moved: its old and its new place. */
  moves?: { from: string; to: string } | null;
  /** The library this one would take the place of. */
  replaces?: { name: string; owner: string | null };
};

export type StartedLibrary = {
  host: LibraryHost;
  repository: string;
  name: string;
  invitation: string;
  /** Where people are given access at the host. */
  access: string;
  approvalRule: string;
  /** What the host answered when it was asked for the rule; empty when it said nothing. */
  said?: string;
  state: { asksApproval: boolean | null };
};

/** What Mesa found in a repository that has Skills already; nothing was changed there. */
export type LibraryLook = {
  repository: string;
  url: string;
  host: LibraryHost;
  /** The company whose library it is already. */
  library: string | null;
  /** `setup` ones are the team's own setup of an agent, which can only be copied. */
  ready: { name: string; setup: boolean }[];
  change: { name: string; setup: boolean; why: string }[];
  /** It can be the library where it is. */
  inPlace: boolean;
  whyNot: string | null;
};

/** A library copied to the other host. */
export type MovedLibrary = {
  from: string;
  to: string;
  host: LibraryHost;
  invitation: string;
  /** This Mac uses the new place; not where the company's file still names the old one. */
  joined: boolean;
};

/** Someone, or a team, who can open the library's repository. */
export type LibraryPerson = {
  /** The word a command takes for them. */
  who: string;
  kind: string;
  name: string;
  detail: string;
};
export type LibraryAccess = {
  host: LibraryHost;
  page: string;
  people: (LibraryPerson & {
    can: 'use' | 'change' | 'manage';
    invited: boolean;
    /** Whether that invitation ran out. */
    expired?: boolean;
  })[];
  /** None when the repository is a person's own. */
  organization?: string | null;
};
/**
 * Given, with a warning when the host gave something else than was asked; or what an invitation would
 * mean before one is sent: by email, or with the right to change where the host has no smaller one.
 */
export type GivenAccess =
  | { given: true; warning?: string | null }
  | { given: false; who: string; can: 'use' | 'change' | 'manage'; means: string };
