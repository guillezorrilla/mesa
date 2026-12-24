import type { FileAt } from '@/features/git/blame/useBlame';
import type { Call } from '@/lib/calls/useCommand';
import type { FileTab } from './tab';
import type { createTabList } from './tabList';

/** Reads the image a tab shows again when it changed on disk. One that is gone stays as it was. */
export async function redrawImage(
  { find, patch }: Pick<ReturnType<typeof createTabList>, 'find' | 'patch'>,
  tab: FileTab,
  place: FileAt,
  look: Call,
) {
  const { id, viewed, anySize } = tab;
  if (viewed?.kind !== 'image') return;
  const result = await look('files.show', { ...place, anySize, known: viewed.revision });
  // Renamed or read again meanwhile: the next look tells.
  if (result.ok && !result.data.unchanged && find(id)?.viewed === viewed)
    patch(id, { viewed: result.data });
}
