import type { ApiProtocol } from '@mesa/core/browser';
import { NativeSelect } from '@/components/ui/native-select';

export const clients: Record<string, ApiProtocol | undefined> = {
  HTTP: undefined,
  GraphQL: { kind: 'GraphQL', schema: '', operationName: '', variables: '{}' },
  WebSocket: { kind: 'WebSocket', expected: '' },
  'Socket.IO': { kind: 'Socket.IO', event: '', expected: '' },
  Kafka: { kind: 'Kafka', operation: 'Consume', topic: '', offset: '0', count: 1, expected: '' },
  MQTT: { kind: 'MQTT', topic: '', expected: '' },
  gRPC: { kind: 'gRPC', schema: '', method: '' },
  MCP: { kind: 'MCP', method: 'tools/list' },
  AI: { kind: 'AI', provider: 'OpenAI', model: '' },
  Data: { kind: 'Data', limit: 100 },
  SOAP: { kind: 'SOAP', action: '' },
  SSE: { kind: 'SSE', lastEventId: '', eventName: '' },
};

export function ProtocolField({
  value,
  onChange,
}: {
  value: string;
  onChange: (value: string) => void;
}) {
  return (
    <NativeSelect
      aria-label="Request client"
      value={value}
      onChange={(e) => onChange(e.target.value)}
    >
      {Object.keys(clients).map((name) => (
        <option key={name} value={name}>
          {name}
        </option>
      ))}
    </NativeSelect>
  );
}
