import type { CompanyScreen } from '@mesa/core';
import { CircleCheck, CirclePlay, Eye, EyeOff, Lock, type LucideIcon } from 'lucide-react';

/** What a company set on a Mac, what it sees and what it cannot, and what going on does there. */
export function CompanyWords({ screen }: { screen: CompanyScreen }) {
  const { company } = screen;
  const parts: [LucideIcon, string, string[]][] = [
    [Lock, `Set by ${company}`, screen.sets],
    [Eye, `${company} sees`, screen.sees.length ? screen.sees : ['Only what you share']],
    [EyeOff, `${company} cannot see`, screen.hides],
    [CirclePlay, 'When you continue', screen.will],
    [CircleCheck, 'Already on', screen.sends ? [screen.sends] : []],
  ];
  return (
    <ul className="grid gap-4" data-testid="company-words">
      {parts
        .filter(([, , lines]) => lines.length > 0)
        .map(([Icon, title, lines]) => (
          <li key={title} className="flex gap-3 text-sm">
            <Icon aria-hidden className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
            <div className="min-w-0">
              <p className="font-medium">{title}</p>
              <ul className="list-disc pl-4 text-muted-foreground marker:text-muted-foreground/60">
                {lines.map((line) => (
                  <li key={line}>{line}</li>
                ))}
              </ul>
            </div>
          </li>
        ))}
    </ul>
  );
}
