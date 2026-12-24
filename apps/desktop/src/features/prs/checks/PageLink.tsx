import { ExternalLink as ExternalIcon } from 'lucide-react';
import { ExternalLink } from '@/components/controls/ExternalLink';

/** The way to a check's or a pull request's own page, drawn as an icon; `label` names it. */
export function PageLink(props: { href: string; label: string }) {
  return (
    <ExternalLink
      href={props.href}
      className="grid size-8 shrink-0 place-items-center rounded-md text-muted-foreground outline-none hover:bg-accent hover:text-foreground focus-visible:ring-[3px] focus-visible:ring-ring/50"
    >
      <ExternalIcon aria-label={props.label} className="size-4" />
    </ExternalLink>
  );
}
