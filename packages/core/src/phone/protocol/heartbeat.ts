import type { AcceptedSocket } from './mailbox.js';

const PING_MS = 5000;
// Reserve 200 ms for timer dispatch and painting the offline note on the phone.
const DEAD_MS = 2 * PING_MS - 200;
// Leave a second for the round trip when the Mac's last ping is already five seconds old.
const PRESENCE_MS = 4000;

type Clock = { wait: (ms: number) => Promise<void>; now: () => Date };

/** One authenticated socket. Older peers close on unknown frames, so only start after ping:true. */
export function heartbeat(clock: Clock, socket: AcceptedSocket, lost: () => void) {
  let stopped = false;
  let pending = false;
  const beat = async () => {
    while (!stopped) {
      await clock.wait(PING_MS);
      if (stopped) return;
      if (pending) return lost();
      pending = true;
      socket.send('{"t":"ping"}');
    }
  };
  void beat();
  return {
    pong: () => {
      pending = false;
    },
    stop: () => {
      stopped = true;
    },
  };
}

/** A relay pong says nothing about a Mac. Ask for its last heartbeat only while using the relay.
 * Use elapsed time, so the Mac, Broker and phone clocks need not agree. */
export function presence(clock: Clock, socket: AcceptedSocket, offline: (value: boolean) => void) {
  let stopped = false;
  let deadline: Promise<void> | undefined;
  let sent: number | undefined;
  const expireAfter = (ms: number) => {
    const mine = clock.wait(ms);
    deadline = mine;
    void mine.then(() => {
      if (stopped || deadline !== mine) return;
      deadline = undefined;
      offline(true);
    });
  };
  const poll = async () => {
    while (!stopped) {
      // Each poll replaces an unanswered request without extending the Mac's deadline.
      if (!deadline) expireAfter(DEAD_MS);
      sent = clock.now().getTime();
      socket.send('{"t":"presence"}');
      await clock.wait(PRESENCE_MS);
    }
  };
  void poll();
  return {
    answer(age: number | null | undefined) {
      if (stopped || sent === undefined) return;
      const left = DEAD_MS - (age ?? DEAD_MS) - (clock.now().getTime() - sent);
      sent = undefined;
      deadline = undefined;
      if (age === undefined) return; // Pre-heartbeat Mac. Its calls establish availability.
      offline(left <= 0);
      if (left > 0) expireAfter(left);
    },
    stop: () => {
      stopped = true;
    },
  };
}
