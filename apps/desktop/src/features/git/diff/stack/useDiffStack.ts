import { type KeyboardEvent, useEffect, useEffectEvent, useRef, useState } from 'react';
import { useElementWidth } from '@/lib/window/useElementSize';
import type { DiffFile } from '../diffFiles';
import { diffTree, treeOrder } from '../fileList/diffTree';
import { useListMode } from '../fileList/useListMode';
import { useDiffPlace } from './useDiffPlace';
import { useViewed } from './useViewed';

/** Under this many pixels the list opens over the diff, and is closed until asked for. */
const NARROW = 620;
/** Under this many, two columns of code are too thin to read. */
const TWO_COLUMNS = 640;

const typing = (target: EventTarget | null) =>
  target instanceof HTMLElement &&
  Boolean(target.closest('input:not([type=checkbox], [type=range]), textarea, [contenteditable]'));

/**
 * A patch's files as one long diff beside their list: the order they show in, which one is in view,
 * which are folded (those marked Viewed in `place`, until they change), and the keys: F7 and Shift
 * F7 go to the next and previous change, j and k to the next and previous file. `ordered`: the
 * files come in the order of a list of the caller's own.
 */
export function useDiffStack(
  patch: DiffFile[],
  place: string,
  { ordered, list: listAtFirst }: { ordered?: boolean; list?: boolean } = {},
) {
  const room = useRef<HTMLDivElement>(null);
  const width = useElementWidth(room, 1200);
  const narrow = width < NARROW;
  const scroller = useRef<HTMLDivElement>(null);
  const [asTree, toggleTree] = useListMode();
  const tree = asTree && !ordered ? diffTree(patch) : undefined;
  const files = tree ? treeOrder(tree) : patch;
  const { isViewed, setViewed } = useViewed(place);
  // Folded or opened by hand, against what Viewed says.
  const [byHand, setByHand] = useState<Readonly<Record<string, boolean>>>({});
  const folded = (file: DiffFile) => byHand[file.key] ?? isViewed(file);
  const fold = (file: DiffFile, shut: boolean) =>
    setByHand((last) => ({ ...last, [file.key]: shut }));
  // Shown or not as last asked; until then, when there is the room.
  const [list, setList] = useState(listAtFirst);
  const where = useDiffPlace(files, scroller, folded, (file) => fold(file, false));
  const move = (by: -1 | 1) => {
    const next = files[files.findIndex((file) => file.key === where.current?.key) + by];
    if (next) where.show(next.key);
  };
  /** Acts on its keys, outside a text field; true when it did. */
  const walk = (event: globalThis.KeyboardEvent | KeyboardEvent) => {
    if (event.metaKey || event.ctrlKey) return false;
    if (event.key === 'F7') where.step(event.shiftKey ? -1 : 1);
    else if (typing(event.target)) return false;
    else if (event.key === 'j' || event.key === 'k') move(event.key === 'j' ? 1 : -1);
    else return false;
    return true;
  };
  // With the keyboard nowhere, the diff on screen has F7.
  const anywhere = useEffectEvent((event: globalThis.KeyboardEvent) => {
    if (event.target === document.body && event.key === 'F7' && walk(event)) event.preventDefault();
  });
  useEffect(() => {
    const onKey = (event: globalThis.KeyboardEvent) => anywhere(event);
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, []);
  const listShown = list ?? !narrow;
  return {
    /** Goes on what holds the diff and its list, there from the start: its width decides below. */
    room,
    narrow,
    /** Whether side by side has the room for it. */
    twoColumns: width >= TWO_COLUMNS,
    scroller,
    files,
    /** The folder tree the list shows; none while it is flat. */
    tree,
    toggleTree,
    listShown,
    toggleList: () => setList(!listShown),
    /** Shows a file picked in the list, which closes when it is over the diff. */
    pick: (key: string) => {
      if (narrow) setList(false);
      where.show(key);
    },
    folded,
    toggleFold: (file: DiffFile) => fold(file, !folded(file)),
    isViewed,
    setViewed: (file: DiffFile, viewed: boolean) => {
      setViewed(file, viewed);
      setByHand((last) => {
        const next = { ...last };
        delete next[file.key];
        return next;
      });
    },
    ...where,
    onKeyDown: (event: KeyboardEvent) => {
      if (walk(event)) event.preventDefault();
    },
  };
}

export type DiffStackState = ReturnType<typeof useDiffStack>;
