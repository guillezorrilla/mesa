import { splitMessage } from './cloud-entry.js';
import type { CloudErrorGroup } from './errors.js';
import type { CloudLogEntry } from './gcp.js';

// Fix in session's goal (CONTEXT.md, Cloud Logs): what a session started from an error group is
// asked to do. The log text is fenced as data, as Ask fences it: a log line that reads like an
// instruction is something a service printed. Pure, so the app bundles entryGroup.

/** One entry as an error group of one, for Fix in session from the Explorer. */
export function entryGroup(entry: CloudLogEntry): CloudErrorGroup {
  return {
    project: entry.project,
    id: entry.id,
    message: splitMessage(entry.message).head,
    sample: entry.message,
    count: 1,
    firstSeen: entry.time,
    lastSeen: entry.time,
    services: entry.service ? [entry.service] : [],
    badge: null,
    source: 'logs',
  };
}
