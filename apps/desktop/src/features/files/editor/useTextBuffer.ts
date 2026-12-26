import { useEffect, useEffectEvent, useRef, useState } from 'react';
import { bufferOf, type Kept, takeText, textOf } from '../tabs/buffer';
import { useMonaco } from './monaco/loadMonaco';

/** The editor's buffer of a text its caller holds; `onChange` tells only what the person typed. */
export function useTextBuffer(props: {
  path: string;
  value: string;
  onChange: (text: string) => void;
}) {
  const { path, value } = props;
  const monaco = useMonaco();
  const [buffer, setBuffer] = useState<Kept>();
  const taking = useRef(false);
  const text = useEffectEvent(() => value);
  const changed = useEffectEvent((next: string) => {
    if (!taking.current && next !== value) props.onChange(next);
  });
  useEffect(() => {
    if (!monaco) return;
    const made = bufferOf(monaco, { text: text() }, path, () => changed(textOf(made)));
    setBuffer(made);
    return () => {
      setBuffer(undefined);
      made.model.dispose();
    };
  }, [monaco, path]);
  // The page put another text there: Discard, or what it saved.
  useEffect(() => {
    if (!buffer || buffer.model.isDisposed() || textOf(buffer) === value) return;
    taking.current = true;
    takeText(buffer, value);
    taking.current = false;
  }, [buffer, value]);
  return buffer;
}
