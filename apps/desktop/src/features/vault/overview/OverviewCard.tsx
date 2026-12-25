import type { LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import { SectionLabel } from '@/components/layout/SectionLabel';

/** One card of the project overview: an icon, a title with its count, and its content. */
export function OverviewCard(props: {
  title: string;
  icon: LucideIcon;
  count?: number;
  testId?: string;
  children: ReactNode;
}) {
  const Icon = props.icon;
  return (
    <section
      aria-label={props.title}
      data-testid={props.testId}
      className="min-w-0 rounded-xl border bg-card"
    >
      <SectionLabel className="flex items-center gap-2 border-b px-4 py-2.5">
        <Icon aria-hidden className="size-3.5" />
        <span className="flex-1">{props.title}</span>
        {props.count !== undefined && <span className="tabular-nums">{props.count}</span>}
      </SectionLabel>
      <div className="p-2">{props.children}</div>
    </section>
  );
}
