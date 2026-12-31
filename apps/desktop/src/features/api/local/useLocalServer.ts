import { useSyncExternalStore } from 'react';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { type LocalKind, localServers } from './localServer';

/** The mock or capture server of this Mac: what it shows now, and how to start and stop it. */
export function useLocalServer<K extends LocalKind>(kind: K) {
  const { follow } = usePlatform();
  const server = localServers(follow)[kind];
  const view = useSyncExternalStore(server.subscribe, server.view);
  return { ...view, start: server.start, tell: server.tell, stop: server.stop };
}
