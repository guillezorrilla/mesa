import type { ComponentProps, ReactNode } from 'react';
import { ExternalLink } from './ExternalLink';

/** A link inside a text: `onOpen` follows it, else the system's browser does. */
export function TextLink({
  href,
  onOpen,
  children,
  ...button
}: { href: string; onOpen?: () => void; children: ReactNode } & ComponentProps<'button'>) {
  if (!onOpen) return <ExternalLink href={href}>{children}</ExternalLink>;
  return (
    <button
      {...button}
      type="button"
      title={href}
      className="rounded-sm text-left text-primary underline underline-offset-2 outline-none focus-visible:ring-[3px] focus-visible:ring-ring/80"
      onClick={onOpen}
    >
      {children}
    </button>
  );
}
