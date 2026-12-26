import { GitPullRequest, Link, Ticket } from 'lucide-react';

/** The mark of what a link of an item points at. */
export function LinkIcon({ kind }: { kind: string | undefined }) {
  const Icon = kind === 'pull-request' ? GitPullRequest : kind === 'ticket' ? Ticket : Link;
  return <Icon aria-hidden className="size-3.5 shrink-0" />;
}
