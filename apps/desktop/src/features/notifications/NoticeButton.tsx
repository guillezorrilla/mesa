import type { ReactNode } from 'react';

/** A notice's action. */
export function NoticeButton(props: {
  disabled?: boolean;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      className="rounded-full bg-accent px-3 py-1 text-xs font-medium hover:bg-accent/70 disabled:opacity-50"
      disabled={props.disabled}
      onClick={props.onClick}
    >
      {props.children}
    </button>
  );
}
