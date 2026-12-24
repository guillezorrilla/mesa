import { useKept } from '@/lib/keptValue';
import type { DiffFile } from '../diffFiles';

/** How many places (a session, a checkout, a pull request) keep what was viewed in them. */
const PLACES = 50;
type Viewed = Record<string, Record<string, string>>;

function read(text: string | undefined): Viewed {
  try {
    return JSON.parse(text ?? '{}') as Viewed;
  } catch {
    return {};
  }
}

/**
 * The files a person marked Viewed in `place`, kept on this machine with what each was a change of:
 * one that has changed since is not viewed any more.
 */
export function useViewed(place: string) {
  const [kept, keep] = useKept('mesa.diff.viewed');
  const all = read(kept);
  const mine = all[place] ?? {};
  return {
    isViewed: (file: DiffFile) => mine[file.key] === file.mark,
    setViewed: (file: DiffFile, viewed: boolean) => {
      // Read again: another diff may have kept one of its own since.
      const { [place]: last = {}, ...others } = all;
      const next = { ...last };
      if (viewed) next[file.key] = file.mark;
      else delete next[file.key];
      const places = Object.entries({ ...others, [place]: next }).slice(-PLACES);
      keep(JSON.stringify(Object.fromEntries(places)));
    },
  };
}
