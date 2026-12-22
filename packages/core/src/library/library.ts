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
        /** Empty when the approver took something back alone. */
        author: string;
        /** None for the first version. */
        approver: string | null;
      };
      skills: { name: string; on: boolean }[];
      off: string[];
      /** The number of the last change of roles this Mac took. */
      roles: number;
      /** The versions and changes of roles after the good ones that this Mac refused. */
      refused: { kind: 'version' | 'roles'; number: number; why: string }[];
      checkedAt: string;
      /** Why the last look could not reach the repository. */
      problem?: string;
    };
