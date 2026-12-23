import type { CompanyScreen } from '@mesa/core';
import { CircleCheck, CirclePlay, Eye, EyeOff, Lock, type LucideIcon } from 'lucide-react';

/** What a company set on a Mac, what it can see and what it cannot, and what the button `press` does there. */
export function CompanyWords({ screen, press }: { screen: CompanyScreen; press: string }) {
  const { company } = screen;
  const parts: [LucideIcon, string, string[]][] = [
    [Lock, `What ${company} set`, screen.sets],
    [Eye, `What ${company} can see`, screen.sees.length ? screen.sees : ['Only what you share']],
    [EyeOff, `What ${company} cannot see`, screen.hides],
    [CirclePlay, `When you press ${press}`, screen.will],
    [CircleCheck, 'What is on', screen.sends ? [screen.sends] : []],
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
              {lines.map((line) => (
                <p key={line} className="text-muted-foreground">
                  {line}
                </p>
              ))}
            </div>
          </li>
        ))}
    </ul>
  );
}
