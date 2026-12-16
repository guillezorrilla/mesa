import type { ReactNode } from 'react';

/**
 * The Logs panel's one header row: the source, the filters, then on the right Live and the menu.
 * It wraps when the panel is narrow.
 */
export function LogsToolbar(props: {
  source: ReactNode;
  filters: ReactNode;
  live: ReactNode;
  menu: ReactNode;
}) {
  return (
    <header className="flex shrink-0 flex-wrap items-center gap-1.5 border-b bg-card px-2 py-1.5">
      {props.source}
      {props.filters}
      <div className="ml-auto flex items-center">
        {props.live}
        {props.menu}
      </div>
    </header>
  );
}
