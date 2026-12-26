import { useState } from 'react';
import { useRun } from '@/lib/calls/useCommand';

/** A pull request's title and body typed, or as an agent writes them on `generate`. */
export function usePrText(target: { project: string; checkout?: string }) {
  const run = useRun();
  const [title, setTitle] = useState('');
  const [body, setBody] = useState('');
  const [writing, setWriting] = useState(false);
  const generate = (base?: string) => {
    setWriting(true);
    return run('git.prText', { ...target, base })
      .then((text) => {
        if (!text) return;
        setTitle(text.title);
        setBody(text.body);
      })
      .finally(() => setWriting(false));
  };
  return { title, setTitle, body, setBody, writing, generate };
}
