import { projectLabel } from '@mesa/core/phone';

/** The projects the rows name, by their label, each with how many rows it has on `mac`, or on all. */
export function projectChoices(
  rows: readonly { project: string | null; mac?: string }[],
  mac?: string,
) {
  const counts = new Map<string, number>();
  for (const row of rows)
    if (row.project)
      counts.set(row.project, (counts.get(row.project) ?? 0) + (!mac || row.mac === mac ? 1 : 0));
  return [...counts]
    .map(([value, count]) => ({ value, label: projectLabel(value), count }))
    .sort((a, b) => a.label.localeCompare(b.label));
}
