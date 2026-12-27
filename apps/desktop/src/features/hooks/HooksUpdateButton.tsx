import { type ReactNode, useState } from 'react';
import { Button } from '@/components/ui/button';
import { HooksUpdateDialog } from './HooksUpdateDialog';

/** Keep the result open when the recheck replaces the update with the usual control. */
export function HooksUpdateButton(props: {
  needed?: boolean;
  children?: ReactNode;
  onUpdated?: () => void;
}) {
  const [open, setOpen] = useState(false);
  return (
    <>
      {props.needed ? (
        <Button type="button" size="sm" variant="secondary" onClick={() => setOpen(true)}>
          Update hooks
        </Button>
      ) : (
        props.children
      )}
      {open && <HooksUpdateDialog onClose={() => setOpen(false)} onUpdated={props.onUpdated} />}
    </>
  );
}
