import { FitAddon } from '@xterm/addon-fit';
import { type ISearchResultChangeEvent, SearchAddon } from '@xterm/addon-search';
import { type ITerminalOptions, Terminal as Xterm } from '@xterm/xterm';
import { useEffect, useEffectEvent, useRef, useState } from 'react';

/** What a terminal has shown (`mesa scrollback`), in the columns it was shown in. */
export type Shown = { text: string; columns: number };

/** More matches than this are not marked, and count as "1,000+". */
const MOST = 1000;
/** Rows kept of the text: more than tmux keeps, wrapped. */
const ROWS = 200_000;

const MARKS = {
  light: { match: '#ffe9a3', active: '#ffb938' },
  dark: { match: '#5a4714', active: '#a8780c' },
};

/** A light terminal is the one that asks for contrast (xtermColors). */
const marksOf = ({ minimumContrastRatio = 1 }: ITerminalOptions) =>
  MARKS[minimumContrastRatio > 1 ? 'light' : 'dark'];

const wrong = (query: string) => {
  try {
    new RegExp(query);
    return false;
  } catch {
    return true;
  }
};

/** Where the match shown is among all: "3 of 12". */
const position = ({ resultIndex, resultCount }: ISearchResultChangeEvent) => {
  if (!resultCount) return 'No results';
  const all = `${resultCount.toLocaleString('en-US')}${resultCount >= MOST ? '+' : ''}`;
  return resultIndex < 0 ? all : `${(resultIndex + 1).toLocaleString('en-US')} of ${all}`;
};

/**
 * Finds in what a terminal has shown. tmux keeps that, not the terminal's own xterm, so a second one
 * in `host`, which only reads, holds the text and is searched. It starts from the last match.
 */
export function useTerminalFind(props: {
  shown: Shown;
  /** The terminal's font and colours. */
  look: ITerminalOptions;
}) {
  const { shown } = props;
  const host = useRef<HTMLDivElement>(null);
  const reader = useRef<{ term: Xterm; search: SearchAddon }>(null);
  const [ready, setReady] = useState(false);
  const [query, setQuery] = useState('');
  const [flags, setFlags] = useState({ case: false, regex: false });
  const [at, setAt] = useState<ISearchResultChangeEvent>();
  const look = useEffectEvent(() => props.look);
  useEffect(() => {
    if (!host.current) return;
    const { theme, ...text } = look();
    const { active } = marksOf(text);
    const term = new Xterm({
      ...text,
      // The match shown is selected too, and the selection is drawn over its mark.
      theme: { ...theme, selectionBackground: active, selectionInactiveBackground: active },
      cols: shown.columns,
      scrollback: ROWS,
      convertEol: true,
      disableStdin: true,
      // The marks of the matches are decorations, which xterm calls proposed.
      allowProposedApi: true,
    });
    const search = new SearchAddon({ highlightLimit: MOST });
    term.loadAddon(search);
    search.onDidChangeResults(setAt);
    const fit = new FitAddon();
    term.loadAddon(fit);
    term.open(host.current);
    // Its height follows the box, but not its columns: the text keeps the lines it was shown in.
    const fitRows = () => term.resize(shown.columns, fit.proposeDimensions()?.rows || term.rows);
    fitRows();
    const box = new ResizeObserver(fitRows);
    box.observe(host.current);
    let closed = false;
    // Without a cursor: nothing is typed here.
    term.write(`${shown.text}\x1b[?25l`, () => {
      if (!closed) setReady(true);
    });
    reader.current = { term, search };
    return () => {
      closed = true;
      box.disconnect();
      reader.current = null;
      setReady(false);
      term.dispose();
    };
  }, [shown]);
  const invalid = flags.regex && wrong(query);
  const colors = marksOf(props.look);
  const options = {
    caseSensitive: flags.case,
    regex: flags.regex,
    decorations: {
      matchBackground: colors.match,
      matchOverviewRuler: colors.match,
      activeMatchBackground: colors.active,
      activeMatchColorOverviewRuler: colors.active,
    },
  };
  const search = useEffectEvent(() => {
    if (!reader.current) return;
    const { term, search } = reader.current;
    // From the end again, not from the match of the words before.
    term.clearSelection();
    // Else the addon keeps the matches of the last words when only a switch changed.
    search.clearDecorations();
    if (query && !invalid) search.findPrevious(query, options);
  });
  // biome-ignore lint/correctness/useExhaustiveDependencies: each of these is another search.
  useEffect(() => {
    if (ready) search();
  }, [ready, query, flags]);
  const go = (way: 'findNext' | 'findPrevious') => () => {
    if (query && !invalid) reader.current?.search[way](query, options);
  };
  return {
    host,
    query,
    setQuery,
    flags,
    setFlag: (flag: string, on: boolean) => setFlags({ ...flags, [flag]: on }),
    invalid,
    position: query && !invalid && at ? position(at) : undefined,
    next: go('findNext'),
    previous: go('findPrevious'),
  };
}
