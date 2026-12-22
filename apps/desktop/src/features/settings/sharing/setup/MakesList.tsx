import type { ShareGuide } from '@mesa/core';
import { Check } from 'lucide-react';

/** What this setup makes, with every value that was chosen, before anything is made. */
export function MakesList({ guide }: { guide: ShareGuide }) {
  return (
    <ul className="grid gap-2 rounded-lg border px-4 py-3 text-sm" data-testid="bucket-makes">
      {guide.makes.map((line) => (
        <li key={line} className="flex items-start gap-2">
          <Check aria-hidden className="mt-0.5 size-4 shrink-0 text-state-idle" /> {line}
        </li>
      ))}
    </ul>
  );
}
