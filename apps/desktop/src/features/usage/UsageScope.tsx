import { sessionLabel } from '@mesa/core/browser';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { useCommand } from '@/lib/calls/useCommand';

/** All sessions, one live session, or a past session whose usage is still retained. */
export function UsageScope(props: {
  value: string;
  /** Sessions seen in the all-sessions report, so retained ones stay selectable. */
  retained: readonly string[];
  onChange: (session: string) => void;
}) {
  const sessions = useCommand('sessions.all');
  const live = sessions.data?.filter((row) => row.managed && row.agent !== 'terminal') ?? [];
  return (
    <div className="max-w-56">
      <NativeSelect
        size="sm"
        aria-label="Usage scope"
        value={props.value}
        onChange={(event) => props.onChange(event.target.value)}
      >
        <NativeSelectOption value="">All sessions</NativeSelectOption>
        {!sessions.data && sessions.error && (
          <NativeSelectOption disabled value="unread">
            Your sessions could not be read
          </NativeSelectOption>
        )}
        {live.map((row) => (
          <NativeSelectOption key={row.id} value={row.id}>
            {sessionLabel(row)} ({row.id})
          </NativeSelectOption>
        ))}
        {props.retained
          .filter((id) => !live.some((row) => row.id === id))
          .map((id) => (
            <NativeSelectOption key={id} value={id}>
              {id} (retained usage)
            </NativeSelectOption>
          ))}
      </NativeSelect>
    </div>
  );
}
