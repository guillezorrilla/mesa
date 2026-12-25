import { type RefObject, useRef, useState } from 'react';
import { flushSync } from 'react-dom';
import type { DiffFile } from '../diffFiles';
import type { Wanted } from '../GitDiffRows';
import type { LineRef } from '../lines/lineRef';
import { type DiffPlace, lastPassed, nextStop, stopAt, stopsOf } from './diffPlace';

/** A file's header stays at the top while its lines pass under it; a change stops below it. */
const HEADER = 44;
const ROOM = HEADER + 28;

/**
 * Where a person is in a diff of many files that scrolls as one: the file at the top of the
 * scroller (`scrollerRef`), the change stepped to, and the ways to go to another. `folded` files are
 * passed over by the steps, and opened by `unfold` when gone to by name.
 */
export function useDiffPlace(
  files: DiffFile[],
  scrollerRef: RefObject<HTMLElement | null>,
  folded: (file: DiffFile) => boolean,
  unfold: (file: DiffFile) => void,
) {
  const [place, setPlace] = useState<DiffPlace>();
  // The lines to have drawn, so a place far below can be scrolled to.
  const [wanted, setWanted] = useState<{ key: string; lines: Wanted }>();
  // A jump's own scroll is no sign of where the person looks: the next wheel, press or key is.
  const jumping = useRef(false);
  const stops = stopsOf(files.filter((file) => !folded(file)));
  const current = files.find((file) => file.key === place?.key) ?? files[0];
  const sections = () => [
    ...(scrollerRef.current?.querySelectorAll<HTMLElement>('[data-diff-file]') ?? []),
  ];
  const align = (to: DiffPlace, line?: LineRef) => {
    const at = scrollerRef.current;
    const section = sections().find((each) => each.dataset.diffFile === to.key);
    if (!at || !section || !jumping.current) return;
    // A line's cells are in the grid, not in its own element, which has no box.
    const drawn = line
      ? `[data-${line.side ?? 'new'}="${line.line}"]`
      : to.change !== undefined && `[data-change="${to.change}"]`;
    const target = drawn ? section.querySelector(drawn)?.firstElementChild : undefined;
    const top = (target ?? section).getBoundingClientRect().top - at.getBoundingClientRect().top;
    at.scrollTop += top - (target ? ROOM : 0);
  };
  const go = (to: DiffPlace, line?: LineRef) => {
    const file = files.find(({ key }) => key === to.key);
    if (!file) return;
    jumping.current = true;
    flushSync(() => {
      setPlace(to);
      if ((line !== undefined || to.change !== undefined) && folded(file)) unfold(file);
      setWanted({ key: to.key, lines: { change: to.change, line } });
    });
    align(to, line);
    // Lines drawn on the way may be taller than the room held for them.
    requestAnimationFrame(() => align(to, line));
  };
  const step = (by: -1 | 1) => {
    const order = files.map((file) => file.key);
    const next = nextStop(stops, place ?? (current && { key: current.key }), by, order);
    if (next) go(next);
  };

  /** The person scrolled: the file at the top, and the last change passed in it, are where they are. */
  const scrolled = () => {
    const at = scrollerRef.current;
    if (!at || jumping.current) return;
    const top = at.getBoundingClientRect().top;
    const topOf = (each: Element | null) => each?.getBoundingClientRect().top ?? 0;
    const section = lastPassed(sections(), (each) => topOf(each) <= top + HEADER);
    const key = section?.dataset.diffFile;
    if (!section || !key) return;
    const passed = lastPassed(
      [...section.querySelectorAll<HTMLElement>('[data-change]')],
      (line) => topOf(line.firstElementChild) <= top + ROOM + 4,
    );
    const change = passed && Number(passed.dataset.change);
    if (place?.key !== key || place.change !== change) setPlace({ key, change });
  };

  return {
    /** The file in view. */
    current,
    /** The change stepped to or passed, counted over every file; -1 before the first. */
    at: stopAt(stops, place),
    changes: stops.length,
    wanted,
    step,
    scrolled,
    /** The person moved the diff themselves, so its scrolls count again. */
    freed: () => {
      jumping.current = false;
    },
    /** Shows a file from its top, or one of its lines. */
    show: (key: string, line?: LineRef) => go({ key }, line),
  };
}
