import { type CallResult, FINAL_STATES } from '@mesa/core/phone';
import Clock from 'lucide-react-native/icons/clock';
import { use } from 'react';
import { CardGroup } from '@/components/CardGroup';
import { SheetPicker } from '@/components/SheetPicker';
import type { MacRead } from '../mac/tryCall';

/** At once, or queued until one of the project's open sessions is over (`--after`). */
export function AfterField({
  sessions,
  project,
  value,
  onChange,
}: {
  sessions: Promise<MacRead<CallResult<'sessions'>>>;
  project?: string;
  value: string;
  onChange: (after: string, title?: string) => void;
}) {
  const rows = use(sessions).result?.rows ?? [];
  const open = rows.filter(
    (row) => row.project === project && !(FINAL_STATES as ReadonlySet<string>).has(row.state),
  );
  if (!open.length) return null;
  const choices = [
    { value: 'none', label: 'Now' },
    ...open.map((row) => ({ value: row.id, label: `After ${row.title}` })),
  ];
  return (
    <CardGroup>
      <SheetPicker
        variant="row"
        icon={Clock}
        label="Start"
        searchLabel={open.length > 8 ? 'Find a session' : undefined}
        placeholder={value}
        choices={choices}
        value={value}
        onChange={(after) => onChange(after, open.find((row) => row.id === after)?.title)}
      />
    </CardGroup>
  );
}
