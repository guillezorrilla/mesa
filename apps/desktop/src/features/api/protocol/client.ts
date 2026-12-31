import type { ApiProtocol } from '@mesa/core/browser';

const web = ['http:', 'https:'];
const socket = ['ws:', 'wss:'];
const schemes: Partial<Record<ApiProtocol['kind'], string[]>> = {
  WebSocket: socket,
  'Socket.IO': socket,
  MQTT: ['mqtt:', 'mqtts:'],
  Kafka: ['kafka:', 'kafkas:'],
  Data: ['sqlite:', 'csv:', 'postgres:'],
};
const files = ['sqlite:', 'csv:'];

/** The URL schemes a request takes. MCP can also start a program, and GraphQL subscribe on a socket. */
export function schemesOf(client: ApiProtocol | undefined, url: string) {
  if (client?.kind === 'MCP' && isProgram(client, url)) return ['stdio:'];
  if (client?.kind === 'GraphQL' && client.stream && url.trim().startsWith('ws')) return socket;
  return (client && schemes[client.kind]) || web;
}

export const isProgram = (client: ApiProtocol, url: string) =>
  client.kind === 'MCP' && url.trim().startsWith('stdio:');

const isFile = (url: string) => files.some((scheme) => url.trim().startsWith(scheme));

/** What one send is confirmed for: an origin, or the whole file. */
export function destinationOf(client: ApiProtocol | undefined, url: URL) {
  if (!schemesOf(client, url.href).includes(url.protocol) || url.username || url.password)
    return '';
  if (files.includes(url.protocol)) return url.href;
  return [...web, ...socket].includes(url.protocol) ? url.origin : `${url.protocol}//${url.host}`;
}

/** Clients that sign in with a username and password instead of a header. */
export const signsIn = (client: ApiProtocol, url: string) =>
  client.kind === 'Kafka' || client.kind === 'MQTT' || (client.kind === 'Data' && !isFile(url));

export const canDescribe = (client: ApiProtocol) =>
  client.kind === 'GraphQL' || client.kind === 'gRPC' || client.kind === 'Data';

export function addressHint(client: ApiProtocol) {
  switch (client.kind) {
    case 'Data':
      return 'Use sqlite: or csv: with an absolute path, or postgres://host:port/database.';
    case 'MCP':
      return 'Use an HTTP URL, or stdio: with a command to start on this Mac.';
    case 'AI':
      return client.provider === 'Anthropic'
        ? 'Use the full Messages URL.'
        : 'Use the full Chat Completions URL.';
    case 'gRPC':
      return 'Use an HTTP or HTTPS origin.';
    default:
      return `Use ${(schemes[client.kind] ?? web).map((scheme) => `${scheme}//`).join(' or ')}.`;
  }
}

const quoted = (name: string) => `"${name.replaceAll('"', '""')}"`;

/** Reads one listed table. PostgreSQL lists each with its schema in front. */
export function tableQuery(url: string, table: string) {
  const dot = url.trim().startsWith('postgres:') ? table.indexOf('.') : -1;
  const name =
    dot < 0 ? quoted(table) : `${quoted(table.slice(0, dot))}.${quoted(table.slice(dot + 1))}`;
  return `SELECT * FROM ${name}`;
}

/** What a confirmation is about, in words. */
export function confirmation(client: ApiProtocol, url: string) {
  if (isProgram(client, url))
    return 'Mesa starts this command on this Mac and stops it afterwards.';
  if (isFile(url))
    return client.kind === 'Data' && client.write
      ? 'This statement can change this file.'
      : 'Mesa opens this file for reading.';
  return 'Confirm where this request goes. Use TLS for private values to another machine.';
}

export function acceptsMessages(
  client: ApiProtocol,
): client is Extract<ApiProtocol, { kind: 'Socket.IO' | 'WebSocket' | 'MQTT' }> {
  return client.kind === 'Socket.IO' || client.kind === 'WebSocket' || client.kind === 'MQTT';
}
