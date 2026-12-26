import { Children, type ReactNode } from 'react';
import { usePlace } from './usePlace';

/** `text` with the machine's name where it says this Mac; its secrets are files there (ADR-0049). */
export const wordsOn = (text: string, machine?: string) =>
  machine
    ? text
        .replace(/\b(this|your|the) Mac's Keychain/gi, () => `Mesa's own files on ${machine}`)
        .replace(/\b(this|your|the) Mac\b/gi, () => machine)
    : text;

/** Says a text, or the texts among an element's children, of the place the window shows. */
export function useWords() {
  const { machine } = usePlace();
  return (children: ReactNode): ReactNode => {
    if (!machine) return children;
    if (typeof children === 'string') return wordsOn(children, machine);
    if (!Array.isArray(children)) return children;
    return Children.map(children, (child) =>
      typeof child === 'string' ? wordsOn(child, machine) : child,
    );
  };
}
