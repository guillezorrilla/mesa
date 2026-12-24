import type { FoundFile } from '@mesa/core';
import { FIXED_SHORTCUTS } from '@mesa/core/browser';
import { type KeyboardEvent, useRef, useState } from 'react';
import { useRun } from '@/lib/calls/useCommand';
import { pressed } from '@/lib/keyboard/shortcutKeys';
import { externalName } from '../editor/externalEditor';
import { useEditorSettings } from '../editor/useEditorSettings';
import type { FileTarget } from '../tabs/tab';
import type { OpenWay } from '../useOpenFile';
import { type FilesPlace, useFoundFiles } from './useFoundFiles';

export type QuickOpenProps = FilesPlace & {
  onOpen: (target: FileTarget, way?: OpenWay) => void;
  onClose: () => void;
};

/** What is typed in Quick Open, the files it finds, the one picked, and opening it. */
export function useQuickOpenList(props: QuickOpenProps) {
  const { project, checkout } = props;
  const [query, setQuery] = useState('');
  const found = useFoundFiles({ project, checkout }, query);
  const settled = found.answered === query;
  // Picked in one query's list: another's starts on its best match.
  const [picked, setPicked] = useState<{ query?: string; path: string }>();
  const selected =
    picked && picked.query === found.answered ? picked.path : (found.hits[0]?.path ?? '');
  const { openIn, external } = useEditorSettings().settings;
  const run = useRun();
  // Closed by choosing: the keyboard goes to the file, not back to where it was.
  const chosen = useRef(false);
  // The query Enter was pressed on before its answer came; more typing or closing takes it back.
  const awaited = useRef<string>(undefined);
  const openAt = (path: string, line: number | undefined, way?: OpenWay) => {
    chosen.current = true;
    props.onClose();
    props.onOpen({ checkout, path, line, focus: true }, way);
  };
  /** Enter may come before the answer to the last letter, and never opens an older one's file. */
  const openTyped = async (way?: OpenWay) => {
    if (settled) {
      if (selected) openAt(selected, found.line, way);
      return;
    }
    awaited.current = query;
    const answer = await run('files.find', { project, checkout, query, skipIgnored: true });
    const [first] = answer?.hits ?? [];
    if (first && awaited.current === query && !chosen.current)
      openAt(first.path, answer?.line, way);
  };
  return {
    query,
    setQuery: (next: string) => {
      awaited.current = undefined;
      setQuery(next);
    },
    hits: found.hits,
    error: found.error,
    settled,
    selected,
    select: (path: string) => setPicked({ query: found.answered, path }),
    /** The other place a file can open in, once an editor is chosen. */
    other: external.length ? (openIn === 'mesa' ? externalName(external) : 'Mesa') : undefined,
    open: (file: FoundFile) => openAt(file.path, found.line),
    onKeyDown: (event: KeyboardEvent) => {
      if (event.key !== 'Enter' || event.nativeEvent.isComposing) return;
      event.preventDefault();
      void openTyped(pressed(event, FIXED_SHORTCUTS.openOther) ? { other: true } : undefined);
    },
    onCloseAutoFocus: (event: Event) => {
      awaited.current = undefined;
      if (chosen.current) event.preventDefault();
    },
  };
}
