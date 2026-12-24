import { useRef, useState } from 'react';

/**
 * The commit message being typed, and the one `write` has an agent write: it fills an empty box,
 * and waits in `replacing` for a yes when the box holds a typed one.
 */
export function useCommitMessage(write: () => Promise<string | undefined>) {
  const [message, setMessageState] = useState('');
  // What the box holds now, read when a generated message lands after the person typed meanwhile.
  const typed = useRef('');
  const setMessage = (text: string) => {
    typed.current = text;
    setMessageState(text);
  };
  const [generating, setGenerating] = useState(false);
  const [replacing, setReplacing] = useState<string>();
  const generate = async () => {
    setGenerating(true);
    try {
      const written = await write();
      if (written === undefined) return;
      if (typed.current.trim()) setReplacing(written);
      else setMessage(written);
    } finally {
      setGenerating(false);
    }
  };
  return { message, setMessage, generating, generate, replacing, setReplacing };
}
