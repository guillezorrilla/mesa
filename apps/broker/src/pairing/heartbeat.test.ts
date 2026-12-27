import { expect, test, vi } from 'vitest';
import { Pairing } from '../index.js';
import { fakeSocket, memoryState, paired } from './harness.js';

test('the runtime can answer pings in hibernation, and only Mac activity renews its presence', async () => {
  const { state } = memoryState();
  const install = vi.fn();
  vi.stubGlobal(
    'WebSocketRequestResponsePair',
    class {
      constructor(
        readonly request: string,
        readonly response: string,
      ) {}
    },
  );
  try {
    new Pairing({ ...state, setWebSocketAutoResponse: install }, {});
    expect(install).toHaveBeenCalledWith({ request: '{"t":"ping"}', response: '{"t":"pong"}' });
  } finally {
    vi.unstubAllGlobals();
  }

  const p = await paired();
  const { memory, pairing } = p.objectOf(p.pairingId);
  const phone = fakeSocket();
  const mac = fakeSocket();
  memory.sockets.push(phone, mac);
  const ask = () => pairing.webSocketMessage(phone, '{"t":"presence"}');
  await pairing.webSocketMessage(phone, JSON.stringify({ t: 'auth', token: p.phoneToken }));
  await ask();
  expect(phone.sent.at(-1)).toEqual({ t: 'presence', age: null });
  await pairing.webSocketMessage(mac, JSON.stringify({ t: 'auth', token: p.macToken, ping: true }));
  const last = p.clock.now;
  p.clock.now = new Date(last.getTime() + 10000);
  memory.state.getWebSocketAutoResponseTimestamp = (socket) =>
    socket === mac ? last : p.clock.now;
  await ask();
  expect(phone.sent.at(-1)).toEqual({ t: 'presence', age: 10000 });
});
