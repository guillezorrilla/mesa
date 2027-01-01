import { useEffect, useRef, useState } from 'react';
import { useToast } from '@/components/status/Toast';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { spokenText } from './spokenText';

/** Reads one reply aloud at a time, until its end, `stop`, or the chat is left. */
export function useReader() {
  const { voice } = usePlatform();
  const toast = useToast();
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
      try {
        silence.current = voice.speak(parts, () => {
          silence.current = undefined;
          setReading(undefined);
        });
        setReading(id);
      } catch (error) {
        toast(error instanceof Error ? error.message : String(error), 'alert');
      }
    },
  };
}

export type Reader = ReturnType<typeof useReader>;
