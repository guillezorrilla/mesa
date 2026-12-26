import {
  Info,
  Lightbulb,
  type LucideIcon,
  MessageSquareWarning,
  OctagonAlert,
  TriangleAlert,
} from 'lucide-react';
import type { ComponentProps } from 'react';
import { cn } from '@/lib/utils';
import { placeOf } from './markdownParts';

const KINDS: Record<string, { title: string; icon: LucideIcon; tone: string; box: string }> = {
  note: {
    title: 'Note',
    icon: Info,
    tone: 'text-state-working',
    box: 'border-state-working/30 bg-state-working/5',
  },
  tip: {
    title: 'Tip',
    icon: Lightbulb,
    tone: 'text-state-done',
    box: 'border-state-done/30 bg-state-done/5',
  },
  important: {
    title: 'Important',
    icon: MessageSquareWarning,
    tone: 'text-tracker-linear',
    box: 'border-tracker-linear/30 bg-tracker-linear/5',
  },
  warning: {
    title: 'Warning',
    icon: TriangleAlert,
    tone: 'text-state-waiting',
    box: 'border-state-waiting/30 bg-state-waiting/5',
  },
  caution: {
    title: 'Caution',
    icon: OctagonAlert,
    tone: 'text-state-failed',
    box: 'border-state-failed/30 bg-state-failed/5',
  },
};

/** A quote, or for one marked as a callout its titled box. */
export function Quote(
  props: ComponentProps<'blockquote'> & { 'data-callout'?: string; 'data-title'?: string },
) {
  const kind = KINDS[props['data-callout'] ?? ''];
  if (!kind) return <blockquote {...placeOf(props)}>{props.children}</blockquote>;
  const Icon = kind.icon;
  return (
    <div
      role="note"
      data-callout={props['data-callout']}
      className={cn('space-y-1.5 rounded-md border px-3.5 py-2.5', kind.box)}
      {...placeOf(props)}
    >
      <p className={cn('flex items-center gap-2 font-medium', kind.tone)}>
        <Icon aria-hidden className="size-4 shrink-0" />
        {props['data-title'] || kind.title}
      </p>
      {props.children}
    </div>
  );
}
