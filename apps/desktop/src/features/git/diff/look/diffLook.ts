import type { DiffLayout } from '../GitDiffRows';

/** How every diff is drawn, as the view menu sets it. */
export type DiffLook = {
  /** None picked: each place starts with its own. */
  layout?: DiffLayout;
  /** Dots and lines where spaces and tabs are. */
  whitespace: boolean;
  /** Changes that are only white space are left out. */
  ignoreSpace: boolean;
  wrap: boolean;
  numbers: boolean;
  /** Longer unchanged runs fold. */
  collapse: boolean;
};

export const DEFAULT_LOOK: DiffLook = {
  whitespace: false,
  ignoreSpace: false,
  wrap: false,
  numbers: true,
  collapse: true,
};
