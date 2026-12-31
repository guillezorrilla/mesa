import type { ApiProtocol } from '@mesa/core/browser';
import { useId } from 'react';
import { Input } from '@/components/ui/input';
import { NativeSelect } from '@/components/ui/native-select';

type Mqtt = Extract<ApiProtocol, { kind: 'MQTT' }>;
export function MqttFields({ client, update }: { client: Mqtt; update: (next: Mqtt) => void }) {
  const id = useId();
  return (
    <>
      <label htmlFor={`${id}topic`} className="grid gap-1">
        Subscribe and publish to
        <Input
          id={`${id}topic`}
          aria-label="MQTT topic"
          placeholder="fleet/ships"
          value={client.topic}
          onChange={(e) => update({ ...client, topic: e.target.value })}
        />
      </label>
      <div className="grid gap-3 @md/fields:grid-cols-2">
        <label htmlFor={`${id}qos`} className="grid gap-1">
          Delivery
          <NativeSelect
            id={`${id}qos`}
            aria-label="MQTT delivery"
            value={client.qos ?? 0}
            onChange={(e) => update({ ...client, qos: Number(e.target.value) as 0 | 1 | 2 })}
          >
            <option value="0">QoS 0, at most once</option>
            <option value="1">QoS 1, at least once</option>
            <option value="2">QoS 2, exactly once</option>
          </NativeSelect>
        </label>
        <label htmlFor={`${id}retain`} className="grid gap-1">
          Broker storage
          <NativeSelect
            id={`${id}retain`}
            aria-label="Broker storage"
            value={client.retain ? 'retain' : 'none'}
            onChange={(e) => update({ ...client, retain: e.target.value === 'retain' })}
          >
            <option value="none">Do not retain</option>
            <option value="retain">Retain last message</option>
          </NativeSelect>
        </label>
      </div>
      {client.retain && (
        <p className="text-muted-foreground">
          Each publish replaces the retained message for future subscribers.
        </p>
      )}
    </>
  );
}
