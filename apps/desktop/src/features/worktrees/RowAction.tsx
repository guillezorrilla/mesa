import type { ReactNode } from 'react';

/** One of a row's hover actions; its click stays off the row. */
export function RowAction(props: {
  label: string;
  disabled: boolean;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      aria-label={props.label}
      title={props.label}
      disabled={props.disabled}
      onClick={(event) => {
        // The row's own click would start or open a session too.
        event.stopPropagation();
        props.onClick();
      }}
      className="rounded p-1 text-muted-foreground hover:bg-accent hover:text-foreground disabled:opacity-50 [&_svg]:size-3.5"
    >
      {props.children}
    </button>
  );
}
