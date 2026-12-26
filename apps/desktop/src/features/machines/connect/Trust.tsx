import type { ReactNode } from 'react';
import { Button } from '@/components/ui/button';

/** Asks whether the computer that answers with this key is the person's. */
export function Trust(props: {
  stand: { message: string; fingerprint?: string };
  onYes: (fingerprint: string) => void;
}) {
  const { message, fingerprint } = props.stand;
  return (
    <>
      <p className="text-sm">{message}</p>
      <Code>{fingerprint}</Code>
      <Button size="sm" onClick={() => fingerprint && props.onYes(fingerprint)}>
        Trust and go on
      </Button>
    </>
  );
}

export const Code = ({ children }: { children: ReactNode }) => (
  <pre className="select-text whitespace-pre-wrap wrap-anywhere rounded-md bg-muted px-3 py-2 font-mono text-xs">
    {children}
  </pre>
);
