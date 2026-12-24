import type { FileSearch as Found } from '@mesa/core';
import { useEffect, useEffectEvent, useState } from 'react';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';

/** What the tree asks to be searched for: a text, or a folder to search in. */
export type FileAsked = { query?: string; folder?: string };

/** The Search pane's words, mode and folder, and what they found; one it is `asked` runs at once. */
export function useFileSearch(props: { project: string; checkout?: string; asked?: FileAsked }) {
  const { asked } = props;
  const [query, setQuery] = useState(asked?.query ?? '');
  const [mode, setMode] = useState<'name' | 'content'>(asked ? 'content' : 'name');
  const [folder, setFolder] = useState(asked?.folder ?? '');
  const [found, setFound] = useState<Found>();
  const run = useRun();
  const { acting, act } = useAct();
  const search = () =>
    act(async () => {
      const result = await run('files.search', {
        project: props.project,
        checkout: props.checkout,
        query,
        content: mode === 'content',
        folder,
      });
      if (result) setFound(result);
    });
  const searchAsked = useEffectEvent(() => {
    if (asked?.query) void search();
  });
  useEffect(() => searchAsked(), []);
  return { query, setQuery, mode, setMode, folder, setFolder, found, acting, search };
}
