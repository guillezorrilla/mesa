import { BUCKET_LABELS, type PhonePr, projectLabel } from '@mesa/core/phone';
import { ALL, keptChoice } from '../../lib/keptChoice';
import { matchesText } from '../../lib/matchesText';

export type PrSection = { key: string; title: string; short: string; data: PhonePr[] };

/** A bucket's name on the picker, where its heading does not fit. */
const SHORT: Record<keyof typeof BUCKET_LABELS, string> = {
  need: 'To review',
  updated: 'Updated',
  waiting: 'Waiting',
  other: 'Not for you',
};

/** The queue in Mesa's buckets, most urgent first (BUCKET_LABELS); a bucket this app does not know comes last. */
export function groupPrs(prs: readonly PhonePr[]): PrSection[] {
  const known = Object.entries(BUCKET_LABELS).map(([key, title]) => ({
    key,
    title,
    short: SHORT[key as keyof typeof BUCKET_LABELS],
    data: prs.filter((pr) => pr.bucket === key),
  }));
  const other = prs.filter((pr) => !(pr.bucket in BUCKET_LABELS));
  return [...known, { key: 'unknown', title: 'Other', short: 'Other', data: other }].filter(
    (section) => section.data.length,
  );
}

/**
 * The status options over the queue: All, then each bucket listed with how many PRs it holds; none
 * while a single bucket is listed.
 */
export function bucketChoices(sections: readonly PrSection[]) {
  if (sections.length < 2) return [];
  return [
    {
      value: ALL,
      label: 'All statuses',
      count: sections.reduce((n, section) => n + section.data.length, 0),
    },
    ...sections.map((s) => ({ value: s.key, label: s.short, count: s.data.length })),
  ];
}

/** Build both pickers before searching so a miss never hides the selected filters. */
export function prQueue(
  prs: readonly PhonePr[],
  keptProject: string | undefined,
  keptBucket: string | undefined,
  query: string,
) {
  const counts = new Map<string, number>();
  for (const { project } of prs) counts.set(project, (counts.get(project) ?? 0) + 1);
  const projects = [...counts]
    .map(([value, count]) => ({ value, label: projectLabel(value), count }))
    .sort((a, b) => a.label.localeCompare(b.label));
  projects.unshift({ value: ALL, label: 'All projects', count: prs.length });
  const project = keptChoice(projects, keptProject);
  const groups = groupPrs(project === ALL ? prs : prs.filter((pr) => pr.project === project));
  const buckets = bucketChoices(groups);
  const bucket = keptChoice(buckets, keptBucket);
  const sections = groups
    .filter((group) => bucket === ALL || group.key === bucket)
    .map((group) => ({
      ...group,
      data: group.data.filter((pr) =>
        matchesText(query, pr.title, projectLabel(pr.project), `#${pr.number}`, pr.author),
      ),
    }))
    .filter((group) => group.data.length);
  return { projects, project, buckets, bucket, sections };
}
