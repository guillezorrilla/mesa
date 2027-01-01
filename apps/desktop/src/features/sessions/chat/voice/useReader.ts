import { useEffect, useRef, useState } from 'react';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { spokenText } from './spokenText';

/** Reads one reply aloud at a time, until its end, `stop`, or the chat is left. */
export function useReader() {
  const { voice } = usePlatform();
  /** The message being read. */
  const [reading, setReading] = useState<string>();
  const silence = useRef<() => void>(undefined);
  const stop = () => {
    silence.current?.();
    silence.current = undefined;
    setReading(undefined);
  };
  useEffect(() => () => silence.current?.(), []);
  return {
    reading,
    stop,
    read: ({ id, text }: { id: string; text: string }) => {
      stop();
      const parts = spokenText(text);
      if (!parts.length) return;
      setReading(id);
      silence.current = voice.speak(parts, () => {
        silence.current = undefined;
        setReading(undefined);
      });
    },
  };
}

export type Reader = ReturnType<typeof useReader>;
