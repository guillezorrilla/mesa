/** The Company library of the profile (CONTEXT.md), as `mesa library status` answers. */
export type CompanyLibrary =
  | { joined: false }
  | {
      joined: true;
      name: string;
      url: string;
      /** The first version's commit id, which this Mac was given. */
      start: string;
      joinedAt: string;
      version: {
        number: number;
        commit: string;
        title: string;
        author: string;
        /** None for the first version. */
        approver: string | null;
      };
      skills: { name: string; on: boolean }[];
      off: string[];
      /** The versions after the one in use that this Mac refused. */
      refused: { number: number; why: string }[];
      checkedAt: string;
      /** Why the last look could not reach the repository. */
      problem?: string;
    };
