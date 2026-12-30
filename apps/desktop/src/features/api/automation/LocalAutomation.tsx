import { Activity } from 'lucide-react';
import { useState } from 'react';
import { MenuRow } from '@/components/controls/MenuRow';
import { usePlace } from '@/lib/place/usePlace';
import { AutomationDialog } from './AutomationDialog';

export function LocalAutomation() {
  const [open, setOpen] = useState(false);
  const { machine, live } = usePlace();
  if (machine !== undefined || !live) return null;
  return (
    <div className="border-t pt-2 text-muted-foreground">
      <MenuRow onClick={() => setOpen(true)}>
        <Activity />
        Local automation
      </MenuRow>
      {open && <AutomationDialog close={() => setOpen(false)} />}
    </div>
  );
}
