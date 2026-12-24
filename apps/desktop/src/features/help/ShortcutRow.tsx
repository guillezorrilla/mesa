import type { ReactNode } from 'react';
import { Kbd } from '@/components/text/Kbd';
import { Muted } from '@/components/text/Muted';

/** A shortcut's name and its key caps, with what can be done to it between them. */
export function ShortcutRow(props: { label: string; shortcut: string; children?: ReactNode }) {
  return (
    <div className="group flex items-center gap-3 py-2 text-sm">
      <span className="flex-1 text-muted-foreground">{props.label}</span>
      {props.children}
      {/* Unbound: its default key was another action's first (unbindTakenDefaults). */}
      {props.shortcut ? <Kbd shortcut={props.shortcut} /> : <Muted size="xs">Not set</Muted>}
    </div>
  );
}
