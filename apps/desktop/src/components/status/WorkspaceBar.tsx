import type { LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';

/** The bar over the workspace for what is wrong with all of it, such as what the company asks for or a machine that is away; `children` are its buttons. */
export function WorkspaceBar(props: {
  label: string;
  testId: string;
  icon: LucideIcon;
  title: string;
  text: string;
  /** More, for whoever mends it. */
  detail?: string | null | undefined;
  children?: ReactNode;
}) {
  const Icon = props.icon;
  return (
    <section
      aria-label={props.label}
      data-testid={props.testId}
      className="flex shrink-0 items-center gap-3 border-b bg-state-waiting/10 px-4 py-2 text-sm"
    >
      <Icon aria-hidden className="size-4 shrink-0 text-state-waiting" />
      <div role="status" className="min-w-0 flex-1">
        <p>
          <span className="font-medium">{props.title}</span>{' '}
          <span className="text-muted-foreground">{props.text}</span>
        </p>
        {props.detail && (
          <p className="break-words text-xs text-muted-foreground">{props.detail}</p>
        )}
      </div>
      {props.children}
    </section>
  );
}
