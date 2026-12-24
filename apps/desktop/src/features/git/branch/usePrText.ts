import { useEffect, useEffectEvent, useRef, useState } from 'react';
import { useRun } from '@/lib/calls/useCommand';

/** A pull request's title and body as an agent writes them, first when this opens, then on `generate`. */
export function usePrText(target: { project: string; checkout?: string }) {
  const run = useRun();
  const [title, setTitle] = useState('');
  const [body, setBody] = useState('');
  const [writing, setWriting] = useState(false);
  const generate = async () => {
    setWriting(true);
    try {
      const text = await run('git.prText', target);
      if (!text) return;
      setTitle(text.title);
      setBody(text.body);
    } finally {
      setWriting(false);
    }
  };
  const generateFirst = useEffectEvent(generate);
  // Once per opening: StrictMode's second mount must not start a second agent run.
  const started = useRef(false);
  useEffect(() => {
    if (started.current) return;
    started.current = true;
    void generateFirst();
  }, []);
  return { title, setTitle, body, setBody, writing, generate };
}
