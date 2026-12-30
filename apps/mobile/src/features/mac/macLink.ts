import {
  type CallResult,
  type MacPath,
  type PhoneCall,
  pairingClient,
  phoneKeys,
  phoneLine,
  type UpdateMessage,
  webSocketConnect,
} from '@mesa/core/phone';
import { randomUUID } from 'expo-crypto';
import type { StoredPairing } from '../pairing/pairingKeys';
import { againOnTimeout } from './againOnTimeout';
import { callLog } from './callLog';
import type { KeptAnswer, KeptAnswers, KeptCall, KeptMethod } from './kept/keptAnswers';

const wait = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));
/** How long after a dropped socket the app dials again, while it is in front. */
const REDIAL_MS = 3000;
/** The same after a socket that worked: most drops are a blip (orca's first retry). */
const QUICK_REDIAL_MS = 250;

/**
 * The phone's line to the Mac (ADR-0027): the Pairing's mailbox over the broker's socket or the
 * Mac's own (#1129), calls that wait for their answers, the updates the Mac pushes, the path in
 * use, how its calls went (`log`), and when the Mac was last heard. `keep` saves the latest seq
 * and verified direct route together. `answers` keeps the last answers for the next cold start.
 */
export function macLink(
  pairing: StoredPairing,
  keep: (pairing: StoredPairing) => void,
  answers: Pick<KeptAnswers, 'keep' | 'get'>,
) {
  const updates = new Set<(update: UpdateMessage) => void>();
  const paths = new Set<(path: MacPath) => void>();
  let unavailable = false;
  let confirmedAt: number | undefined;
  const availability = new Set<() => void>();
  const offline = (value: boolean) => {
    if (value && unavailable) return;
    if (!value) confirmedAt = Date.now();
    unavailable = value;
    for (const changed of availability) changed();
  };
  let heardAt: number | undefined;
  let wanted = false;
  // The Mac was heard on the relay since its last redial.
  let worked = false;
  let opened: string | undefined;
  const log = callLog(Date.now);
  let saved = pairing;
  const update = (change: Partial<StoredPairing>) => {
    saved = { ...saved, ...change };
    keep(saved);
  };
  const line = phoneLine(
    { connect: webSocketConnect, now: () => new Date(), wait, newId: randomUUID },
    { ...pairing, token: pairing.phoneToken, keys: phoneKeys(pairing) },
    {
      offline,
      message: (message) => {
        offline(false);
        if (line.path() === 'relay') worked = true;
        heardAt = Date.now();
        if (message.kind !== 'update') return;
        for (const listener of updates) listener(message);
      },
      path: (path, timedOut) => {
        if (wanted && !timedOut && path === 'relay') log.redialed('direct');
        for (const listener of paths) listener(path);
      },
      relayLost: () => log.redialed('relay'),
      closed: () => {
        if (wanted)
          setTimeout(() => wanted && line.connect(), worked ? QUICK_REDIAL_MS : REDIAL_MS);
        worked = false;
      },
      taken: (takenSeq) => update({ takenSeq }),
      remember: (directUrl) => update({ directUrl }),
    },
  );
  const listen = <T>(set: Set<T>, listener: T) => {
    set.add(listener);
    return () => void set.delete(listener);
  };
  const call = async <M extends PhoneCall['method']>(
    request: Extract<PhoneCall, { method: M }>,
    timeoutMs?: number,
  ): Promise<CallResult<M>> => {
    const result = await log.timed(request.method, line.path, () => line.call(request, timeoutMs));
    const asked: PhoneCall = request;
    if (asked.method !== 'session' || asked.id === opened)
      answers.keep(pairing.pairingId, request, result);
    return result;
  };
  return {
    call,
    pairingId: pairing.pairingId,
    opened: (id: string) => {
      opened = id;
    },
    /** A read (never a write): asked once more when the Mac did not answer in time. */
    read: <M extends PhoneCall['method']>(
      request: Extract<PhoneCall, { method: M }>,
    ): Promise<CallResult<M>> => againOnTimeout(() => call(request)),
    /** The answer kept from the last time `request` was asked, to show while it is asked again. */
    kept: <M extends KeptMethod>(
      request: Extract<KeptCall, { method: M }>,
    ): KeptAnswer<M> | undefined => answers.get(pairing.pairingId, request),
    /** Holds the socket open, dialing again after a drop, until `close`. */
    connect: () => {
      wanted = true;
      line.connect();
    },
    nudge: line.nudge,
    close: () => {
      wanted = false;
      log.paused();
      line.close();
    },
    /** Each update the Mac pushes; returns the unsubscribe. */
    onUpdate: (listener: (update: UpdateMessage) => void) => listen(updates, listener),
    /** The path to the Mac now: the relay, or direct on a LAN or a tailnet. */
    path: line.path,
    /** How the newest calls went, for the Connection screen. */
    log,
    onAvailability: (listener: () => void) => listen(availability, listener),
    unavailable: (failedAt?: number) =>
      unavailable ||
      (failedAt !== undefined && (confirmedAt === undefined || confirmedAt <= failedAt)),
    onPath: (listener: (path: MacPath) => void) => listen(paths, listener),
    /**
     * When the Mac was last heard: by this app since it opened, or by the broker (the Mac's last
     * check-in), whichever is later; undefined when neither knows.
     */
    lastHeard: async () => {
      const info = await pairingClient(fetch, pairing.broker)
        .state(pairing.pairingId, pairing.phoneToken)
        .catch(() => undefined);
      const broker = info?.macSeenAt ? Date.parse(info.macSeenAt) : undefined;
      return Math.max(heardAt ?? 0, broker ?? 0) || undefined;
    },
  };
}

export type MacLink = ReturnType<typeof macLink>;
