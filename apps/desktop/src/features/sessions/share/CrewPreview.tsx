import type { SharePreview } from '@mesa/core';
import { counted } from '@mesa/core/browser';

/** Names every conversation going under the link before Share or Update. */
export function CrewPreview({ crew }: { crew: NonNullable<SharePreview['crew']> }) {
  return (
    <ol className="mt-1 max-h-32 list-inside list-decimal space-y-1 overflow-auto break-words text-muted-foreground text-xs">
      {crew.map((member, index) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: positions identify members in this snapshot.
        <li key={index}>
          {member.title} ({member.repository ?? member.project}),{' '}
          {member.turns ? counted(member.turns, 'turn') : 'no transcript'}
          {member.hasReport && ', latest report'}
          {member.parent > 0 && `, reports to #${member.parent}`}
        </li>
      ))}
    </ol>
  );
}
