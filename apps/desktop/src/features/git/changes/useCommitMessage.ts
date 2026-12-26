import { useRef, useState } from 'react';

/**
 * The commit message being typed, which clears once `land` has committed it, and the one `write`
 * has an agent write: it fills an empty box, and waits in `replace` for a yes when the box holds a
 * typed one.
 */
export function useCommitMessage(
  write: () => Promise<string | undefined>,
  land: (message: string) => Promise<boolean>,
) {
  const [message, setMessageState] = useState('');
  // What the box holds now, read when a generated message lands after the person typed meanwhile.
  const typed = useRef('');
  const setMessage = (text: string) => {
    typed.current = text;
    setMessageState(text);
  };
  const [generating, setGenerating] = useState(false);
  const [replacing, setReplacing] = useState<string>();
  const generate = () => {
    setGenerating(true);
    return write()
      .then((written) => {
        if (written === undefined) return;
        if (typed.current.trim()) setReplacing(written);
        else setMessage(written);
      })
      .finally(() => setGenerating(false));
  };
  /** Resolves true when the commit landed. */
  const commit = async () => {
    const done = await land(message);
    if (done) setMessage('');
    return done;
  };
  const replace =
    replacing === undefined
      ? undefined
      : {
          onReplace: () => {
            setMessage(replacing);
            setReplacing(undefined);
          },
          onCancel: () => setReplacing(undefined),
        };
  return { message, setMessage, generating, generate, commit, replace };
}
