import type { ReactNode } from 'react';
import { ExternalLink } from './ExternalLink';

/** A link inside a text: `onOpen` follows it, else the system's browser does. */
export function TextLink(props: { href: string; onOpen?: () => void; children: ReactNode }) {
  if (!props.onOpen) return <ExternalLink href={props.href}>{props.children}</ExternalLink>;
  return (
    <button
      type="button"
      title={props.href}
      className="rounded-sm text-left text-primary underline underline-offset-2 outline-none focus-visible:ring-[3px] focus-visible:ring-ring/80"
      onClick={props.onOpen}
    >
      {props.children}
    </button>
  );
}
