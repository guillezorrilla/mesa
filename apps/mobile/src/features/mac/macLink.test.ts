import { newKeyPair, sealMessage, sideKeys, webSocketConnect } from '@mesa/core/phone';
import { afterEach, expect, test, vi } from 'vitest';
import { macLink } from './macLink';

vi.mock('expo-crypto', () => ({ randomUUID: () => 'call' }));
vi.mock('@mesa/core/phone', async (original) => ({
  ...(await original<typeof import('@mesa/core/phone')>()),
  webSocketConnect: vi.fn(),
}));

afterEach(() => {
  vi.useRealTimers();
});

function setup() {
  vi.useFakeTimers();
  const send = vi.fn();
  const connect = vi.mocked(webSocketConnect).mockClear();
  connect.mockImplementation(() => ({ send, close: vi.fn() }));
  const phone = newKeyPair();
  const mac = newKeyPair();
  const link = macLink(
    {
      pairingId: 'tide',
      broker: 'https://broker.test',
      phoneToken: 'phone',
      privateKey: phone.privateKey,
      macKey: mac.publicKey,
      sentSeq: 0,
      takenSeq: 0,
    },
    vi.fn(),
    { keep: vi.fn(), get: vi.fn() },
  );
  link.connect();
  const relay = connect.mock.calls[0]?.[1];
  if (!relay) throw new Error('missing relay');
  relay.open();
  relay.message('{"t":"ready","ping":true}');
  const keys = sideKeys({
    side: 'mac',
    privateKey: mac.privateKey,
    peerPublicKey: phone.publicKey,
    pairingId: 'tide',
  });
  return { link, relay, send, connect, keys };
}

test('a live relay polls past missing presence answers and fresh evidence clears a failed listing', async () => {
  const { link, relay, send, connect } = setup();
  await vi.advanceTimersByTimeAsync(5000);
  relay.message('{"t":"pong"}');
  await vi.advanceTimersByTimeAsync(5000);
  relay.message('{"t":"pong"}');
  expect(link.unavailable()).toBe(true);
  expect(connect).toHaveBeenCalledOnce();
  await vi.advanceTimersByTimeAsync(2000);
  expect(send).toHaveBeenLastCalledWith('{"t":"presence"}');
  relay.message('{"t":"presence","age":0}');
  expect(link.unavailable()).toBe(false);

  const failedAt = Date.now();
  const changed = vi.fn();
  link.onAvailability(changed);
  expect(link.unavailable(failedAt)).toBe(true);
  await vi.advanceTimersByTimeAsync(4000);
  relay.message('{"t":"pong"}');
  // Lose a later presence reply while the socket still answers pings.
  send.mockClear();
  await vi.advanceTimersByTimeAsync(4000);
  expect(send).toHaveBeenCalledWith('{"t":"presence"}');
  relay.message('{"t":"presence","age":0}');
  expect(changed).toHaveBeenCalled();
  expect(link.unavailable(failedAt)).toBe(false);
  link.close();
});

test('a missed pong logs one immediate redial and leaves no delayed retry behind', async () => {
  const { link, relay, connect } = setup();
  await vi.advanceTimersByTimeAsync(10_000);
  expect(connect).toHaveBeenCalledTimes(2);
  expect(link.log.events()).toMatchObject([{ kind: 'redial', lost: 'relay', times: 1 }]);
  relay.close();
  // Drop the replacement a second later. Only its own three-second retry may fire.
  await vi.advanceTimersByTimeAsync(1000);
  connect.mock.calls[1]?.[1].close();
  await vi.advanceTimersByTimeAsync(2000);
  expect(connect).toHaveBeenCalledTimes(2);
  await vi.advanceTimersByTimeAsync(1000);
  expect(connect).toHaveBeenCalledTimes(3);
  link.close();
});

test('a socket the Mac was heard on is dialed again at once, a second drop after three seconds', async () => {
  const { link, relay, connect, keys } = setup();
  const box = sealMessage(keys, 1, new Date(), { kind: 'text', text: 'Tide' });
  relay.message(JSON.stringify({ t: 'msg', id: 1, box }));
  relay.close();
  await vi.advanceTimersByTimeAsync(250);
  expect(connect).toHaveBeenCalledTimes(2);
  connect.mock.calls[1]?.[1].close();
  await vi.advanceTimersByTimeAsync(2999);
  expect(connect).toHaveBeenCalledTimes(2);
  await vi.advanceTimersByTimeAsync(1);
  expect(connect).toHaveBeenCalledTimes(3);
  link.close();
});
