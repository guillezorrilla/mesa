// Incidents (CONTEXT.md, Cloud Logs): error groups that belong to one failure, linked in core by
// what their entries share, each link with its reason and strength. Pure, so the app bundles it.

/** Why two groups are linked. */
export type LinkReason = 'trace' | 'request' | 'context' | 'revision' | 'counts';
/** Two groups (by key) linked for `reason`, with what they share and how strongly (0 to 1). */
export type IncidentLink = {
  from: string;
  to: string;
  reason: LinkReason;
  detail: string;
  strength: number;
};
/** Linked groups: their services, when the first started, the likely origin, and every link. */
export type Incident = {
  id: string;
  groups: string[];
  origin: string;
  started: string;
  services: string[];
  links: IncidentLink[];
};

/** A link as words after "they" ("share 212 traces", "rise together, r 0.98 over 14 minutes"). */
export function linkReason(link: Pick<IncidentLink, 'reason' | 'detail'>) {
  switch (link.reason) {
    case 'trace':
      return `share ${link.detail} ${link.detail === '1' ? 'trace' : 'traces'}`;
    case 'request':
      return `share ${link.detail} ${link.detail === '1' ? 'request' : 'requests'}`;
    case 'context':
      return `share ${link.detail}`;
    case 'revision':
      return `run revision ${link.detail}`;
    case 'counts':
      return `rise together, ${link.detail}`;
  }
}

/** Why an incident's groups are linked, in one line: each kind of link once, the strongest. */
export function incidentReasons(links: readonly IncidentLink[]) {
  const strongest = new Map<LinkReason, IncidentLink>();
  for (const link of [...links].sort((a, b) => b.strength - a.strength))
    if (!strongest.has(link.reason)) strongest.set(link.reason, link);
  return `Linked because they ${[...strongest.values()].map(linkReason).join(' and ')}`;
}
