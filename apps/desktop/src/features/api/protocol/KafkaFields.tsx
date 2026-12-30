import type { ApiProtocol } from '@mesa/core/browser';
import { useId } from 'react';
import { Input } from '@/components/ui/input';
import { NativeSelect } from '@/components/ui/native-select';
import { Textarea } from '@/components/ui/textarea';

type Kafka = Extract<ApiProtocol, { kind: 'Kafka' }>;

export function KafkaFields({
  client,
  update,
  body,
  edit,
}: {
  client: Kafka;
  update: (value: Kafka) => void;
  body: string;
  edit: (value: string) => void;
}) {
  const id = useId();
  return (
    <>
      <p className="text-muted-foreground">
        Connect to the leader for partition 0 without credentials. Reads start at the saved offset
        and do not commit it.
      </p>
      <div className="grid gap-3 @md/fields:grid-cols-2">
        <label className="grid gap-1" htmlFor={id}>
          Operation
          <NativeSelect
            id={id}
            aria-label="Kafka operation"
            value={client.operation}
            onChange={(e) =>
              update({ ...client, operation: e.target.value === 'Produce' ? 'Produce' : 'Consume' })
            }
          >
            <option>Consume</option>
            <option>Produce</option>
          </NativeSelect>
        </label>
        <label className="grid gap-1" htmlFor={`${id}topic`}>
          Topic
          <Input
            id={`${id}topic`}
            aria-label="Kafka topic"
            value={client.topic}
            onChange={(e) => update({ ...client, topic: e.target.value })}
          />
        </label>
        {client.operation === 'Consume' && (
          <>
            <label className="grid gap-1" htmlFor={`${id}offset`}>
              Start offset
              <Input
                id={`${id}offset`}
                aria-label="Start offset"
                inputMode="numeric"
                value={client.offset}
                onChange={(e) => update({ ...client, offset: e.target.value })}
              />
            </label>
            <label className="grid gap-1" htmlFor={`${id}count`}>
              Records (1 to 500)
              <Input
                id={`${id}count`}
                aria-label="Record count"
                type="number"
                min={1}
                max={500}
                value={client.count || ''}
                onChange={(e) => update({ ...client, count: Number(e.target.value) })}
              />
            </label>
          </>
        )}
      </div>
      <label className="grid gap-1" htmlFor={`${id}schema`}>
        AsyncAPI payload schema (optional)
        <Textarea
          id={`${id}schema`}
          aria-label="Kafka payload schema"
          className="font-mono"
          spellCheck={false}
          value={client.schema ?? ''}
          placeholder="JSON with type, required, properties and items"
          onChange={(e) => update({ ...client, schema: e.target.value })}
        />
      </label>
      {client.operation === 'Produce' && (
        <label className="grid gap-1" htmlFor={`${id}record`}>
          Record (JSON)
          <Textarea
            id={`${id}record`}
            aria-label="Kafka record"
            spellCheck={false}
            className="min-h-28 font-mono"
            value={body}
            onChange={(e) => edit(e.target.value)}
          />
          <span className="text-muted-foreground">
            Each send appends one record. Cancelling cannot undo a write.
          </span>
        </label>
      )}
    </>
  );
}
