import type { ReactNode } from 'react';
import { SectionLabel } from '@/components/layout/SectionLabel';

/** A named part of an item, its words as wide as the panel. */
export function ItemSection({ name, children }: { name: string; children: ReactNode }) {
  return (
    <section className="space-y-1.5">
      <SectionLabel className="text-[13px]">{name}</SectionLabel>
      {children}
    </section>
  );
}
