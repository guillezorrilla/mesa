import type { ReactNode } from 'react';
import { ExternalLink } from '../../controls/ExternalLink';

/** Draws a link in a text that others wrote: it opens in the browser, never in the app. */
export const externalLink = (href: string, children: ReactNode) => (
  <ExternalLink href={href}>{children}</ExternalLink>
);
