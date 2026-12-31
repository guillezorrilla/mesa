import type { ApiProtocol } from '@mesa/core/browser';
import { useId } from 'react';
import { Input } from '@/components/ui/input';
import { NativeSelect } from '@/components/ui/native-select';

type Data = Extract<ApiProtocol, { kind: 'Data' }>;

export function DataFields({ client, update }: { client: Data; update: (next: Data) => void }) {
  const id = useId();
  return (
    <>
      <div className="grid gap-3 @md/fields:grid-cols-2">
        <label htmlFor={`${id}access`} className="grid gap-1">
          Access
          <NativeSelect
            id={`${id}access`}
            aria-label="Data access"
            value={client.write ? 'write' : 'read'}
            onChange={(e) => update({ ...client, write: e.target.value === 'write' })}
          >
            <option value="read">Read only</option>
            <option value="write">Read and change</option>
          </NativeSelect>
        </label>
        <label htmlFor={`${id}limit`} className="grid gap-1">
          Rows to show (1 to 500)
          <Input
            id={`${id}limit`}
            aria-label="Rows to show"
            type="number"
            min={1}
            max={500}
            value={client.limit || ''}
            onChange={(e) => update({ ...client, limit: Number(e.target.value) })}
          />
        </label>
      </div>
      <p className="text-muted-foreground">
        {client.write
          ? 'This statement can change data. Cancelling cannot undo a change.'
          : 'The source refuses any statement that changes data.'}{' '}
        A CSV file is one table named data. Private columns stay hidden.
      </p>
    </>
  );
}
