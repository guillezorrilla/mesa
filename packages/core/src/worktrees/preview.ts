import type { WorktreeAction } from './facts.js';
import type { WorktreeRow } from './inventory.js';

export type WorktreePreview = {
  action: WorktreeAction;
  project: string;
  token: string;
  paths: string[];
  branch?: string;
  head?: string;
  state?: WorktreeRow['state'];
  holders: string[];
  changes: string[];
  ignored: string[];
  upstream?: string;
  ahead?: number;
  unpublished: boolean;
  teardown?: string[];
  destination?: string;
  /** The ref a recycle resets to. */
  base?: string;
  allowed: boolean;
  reasons: string[];
  /** A remove that `force` may apply anyway: every reason is local work, none a live session. */
  forceable: boolean;
};
