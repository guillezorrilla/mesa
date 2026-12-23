import { Users } from 'lucide-react';
import type { ReactNode } from 'react';

/**
 * The frame of a crew card in a coordinator's chat (#1350, design C): a row of its transcript, a
 * header with the crew icon, its title and what sits beside it, then the card's body.
 */
export function CrewChatCard(props: {
  label: string;
  testId: string;
  title: ReactNode;
  aside?: ReactNode;
  children: ReactNode;
}) {
  return (
    <li className="flex">
      <section
        aria-label={props.label}
        data-testid={props.testId}
        className="w-full overflow-hidden rounded-lg border bg-card"
      >
        <header className="flex min-w-0 items-center gap-2 border-b px-3 py-2">
          <Users aria-hidden className="size-4 shrink-0 text-state-working" />
          {props.title}
          {props.aside}
        </header>
        {props.children}
      </section>
    </li>
  );
}
