import type { CloudErrorGroup } from './errors.js';

// Errors mode's two sources meeting (CONTEXT.md, Cloud Logs): groups made from the logs and Error
// Reporting's, matched by the key the core grouping gives a message.

/** A group's key across projects, as incidents and the app name it. */
export const groupKey = (group: Pick<CloudErrorGroup, 'project' | 'id'>) =>
  `${group.project} ${group.id}`;
