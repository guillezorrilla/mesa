import type { GoogleLink } from '@mesa/core';
import { ArrowUpRight } from 'lucide-react';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { buttonVariants } from '@/components/ui/button';

/** A button that opens a cloud's own page in the browser. */
export const OutLink = ({
  link,
  size = 'sm',
}: {
  link: GoogleLink;
  size?: 'xs' | 'sm' | 'default';
}) => (
  <ExternalLink href={link.url} className={buttonVariants({ size, variant: 'outline' })}>
    {link.label} <ArrowUpRight aria-hidden />
  </ExternalLink>
);
