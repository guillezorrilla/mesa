import { readKept, useKept } from '@/lib/keptValue';
import type { DiffFile } from '../diffFiles';

/** How many places (a session, a checkout, a pull request) keep what was viewed in them. */
const PLACES = 50;
const KEY = 'mesa.diff.viewed';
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
  const [kept, keep] = useKept(KEY);
  const mine = read(kept)[place] ?? {};
  return {
    isViewed: (file: DiffFile) => mine[file.key] === file.mark,
    setViewed: (file: DiffFile, viewed: boolean) => {
      // Read again: another diff may have kept one of its own since.
      const all = read(readKept(KEY));
      const next = { ...all[place] };
      if (viewed) next[file.key] = file.mark;
      else delete next[file.key];
      // The place used last goes last, as the first ones are dropped.
      delete all[place];
      const places = [...Object.entries(all), [place, next]].slice(-PLACES);
      keep(JSON.stringify(Object.fromEntries(places)));
    },
  };
}
