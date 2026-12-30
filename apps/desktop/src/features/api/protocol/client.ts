import type { ApiProtocol } from '@mesa/core/browser';

export function protocolScheme(client?: ApiProtocol) {
  switch (client?.kind) {
    case 'WebSocket':
    case 'Socket.IO':
      return 'ws:';
    case 'MQTT':
      return 'mqtt:';
    case 'Kafka':
      return 'kafka:';
    default:
      return undefined;
  }
}

export function acceptsMessages(
  client: ApiProtocol,
): client is Extract<ApiProtocol, { kind: 'Socket.IO' | 'WebSocket' | 'MQTT' }> {
  return client.kind === 'Socket.IO' || client.kind === 'WebSocket' || client.kind === 'MQTT';
}
