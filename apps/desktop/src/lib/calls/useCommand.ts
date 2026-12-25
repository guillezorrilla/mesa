import type { Result } from '@mesa/core';
import {
  createContext,
  use,
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from 'react';
import { useToast } from '@/components/status/Toast';
import { useClient } from '../bridge/MesaRoot';
import type { CallArgs, Client, CommandName, DataOf } from '../client';
import { usePlace } from '../place/usePlace';

/**
 * What the app says when a sign-in is needed: Mesa's own words name a command, and the bar over the
 * workspace (SignInBar) has the button and the reason.
 */
export const SIGN_IN_FIRST =
  'Your company asks for a sign-in that holds before this can start. See the bar at the top.';

/** The client's `way`, with an internal failure for a bridge that printed no envelope. */
function useClientWay(way: 'call' | 'look') {
  const client = useClient();
  return useCallback(
    async <K extends CommandName>(name: K, ...args: CallArgs<K>): Promise<Result<DataOf<K>>> => {
      try {
        const result = await client[way](name, ...args);
        if (result.ok || result.error.code !== 'sign_in_required') return result;
        return { ok: false, error: { ...result.error, message: SIGN_IN_FIRST } };
      } catch (error) {
        const message = error instanceof Error ? error.message : String(error);
        return { ok: false, error: { code: 'internal', message } };
      }
    },
    [client, way],
  );
}

/** Calls a command and resolves with its envelope, for a caller that reads a failure's code. */
export const useCall = () => useClientWay('call');

/**
 * useCall for a read that a timer or an event asks for again: the same looks never pile up, and
 * one that hangs is given up (client.look).
 */
export const useLook = () => useClientWay('look');

/** What `useCall` returns, for a function that calls commands outside a component. */
export type Call = ReturnType<typeof useCall>;

/** Calls a command and resolves with its data; a failure goes to the toast and resolves undefined. */
export function useRun() {
  const call = useCall();
  const toast = useToast();
  return useCallback(
    async <K extends CommandName>(
      name: K,
      ...args: CallArgs<K>
    ): Promise<DataOf<K> | undefined> => {
      const result = await call(name, ...args);
      if (result.ok) return result.data;
      toast(result.error.message);
    },
    [call, toast],
  );
}

export type CommandError = Extract<Result<unknown>, { ok: false }>['error'];

/** What a busy Mac may answer once and not the next time. */
export const PASSING: readonly CommandError['code'][] = ['internal', 'locked'];
/** How many looks in a row fail so before it is told while an earlier answer shows. */
const GOES_ON = 3;

/**
 * For a read that refreshes by itself: alerts a failure when it first appears or changes, not
 * again while the same one repeats, so a dismissed alert stays closed, also on a screen opened
 * again; a success re-arms it. One that may pass (PASSING) is told once until a success, and while
 * an earlier answer `shows` only when it goes on. `read` names what is read. Pass the failure, or
 * undefined after a success.
 */
export function useNewFailureAlert(read: string) {
  const toast = useToast();
  const client = useClient();
  return useCallback(
    (error: CommandError | undefined, shows = false) => {
      const all = alerted.get(client) ?? new Map<string, Alerted>();
      alerted.set(client, all);
      if (!error) {
        all.delete(read);
        return;
      }
      const last: Alerted = all.get(read) ?? { failures: 0 };
      // One look's failure, heard by each of its readers.
      if (last.last === error) return;
      const failures = last.failures + 1;
      const passing = PASSING.includes(error.code);
      if (passing && shows && failures < GOES_ON) {
        all.set(read, { ...last, failures, last: error });
        return;
      }
      const told = passing ? last.told !== undefined : last.told === error.message;
      const said =
        SAID_BY_THE_BAR.includes(error.code) || (noProfile(error) && !hadProfile(client));
      if (!said && !told) toast(error.message);
      all.set(read, { failures, told: error.message, last: error });
    },
    [toast, client, read],
  );
}
/**
 * No profile yet, which the first run or a machine's setup says and takes care of.
 * shortcut: told by mesa-core's words (profile/config.rs), as its code is any missing thing's; a
 * code of its own when a second caller needs to know.
 */
const noProfile = (error: CommandError) =>
  error.code === 'not_found' && error.message.endsWith('not found; run mesa init --vault <path>');
/** Whether a profile was read before: one that goes away while the app is open is news. */
const hadProfile = (client: Client) =>
  [...(replies.get(client)?.keys() ?? [])].some((key) => key.startsWith('["config.get"'));
/** What the bar over the workspace says, once for every read (ManagedBar, SignInBar, MachineBar). */
const SAID_BY_THE_BAR: readonly CommandError['code'][] = [
  'managed_invalid',
  'sign_in_required',
  'machine_away',
  'machine_lost',
];
/** The failures of a read since its last success, and the message told of them. */
type Alerted = { failures: number; told?: string; last?: CommandError };
const alerted = new WeakMap<Client, Map<string, Alerted>>();

/**
 * The last good reply to each command and its arguments, per client (one per MesaRoot): a screen
 * shown again starts from it while it reloads, rather than from nothing.
 * ponytail: unbounded, one entry per command and arguments read; an LRU if that ever grows large.
 */
const replies = new WeakMap<Client, Map<string, unknown>>();
/** Every mounted reader of each command and its arguments, per client, so one reply reaches them all. */
const readers = new WeakMap<Client, Map<string, Set<(data: unknown) => void>>>();
function readersOf(client: Client, key: string) {
  const byKey = readers.get(client) ?? new Map<string, Set<(data: unknown) => void>>();
  readers.set(client, byKey);
  const found = byKey.get(key) ?? new Set();
  byKey.set(key, found);
  return found;
}
/** Cached reads belong to the folder they read, even when their command arguments stay the same. */
export const CommandScope = createContext<string | undefined>(undefined);
/**
 * How long, in ms, a reply counts as fresh for the reads under it: a reader mounted or shown again
 * (a screen kept under Activity) within that time shows the reply it has without reading again.
 * 0, the default, reads on every mount.
 */
export const FreshFor = createContext(0);
/** When each cached reply arrived, per client, for FreshFor. */
const repliedAt = new WeakMap<Client, Map<string, number>>();
function repliedAtOf(client: Client) {
  const found = repliedAt.get(client) ?? new Map<string, number>();
  repliedAt.set(client, found);
  return found;
}
function repliesOf(client: Client) {
  let found = replies.get(client);
  if (!found) {
    found = new Map();
    replies.set(client, found);
  }
  return found;
}
export type CommandState<T> = {
  data: T | undefined;
  error?: CommandError;
  busy: boolean;
  refresh: () => Promise<void>;
  /**
   * refresh, its reply shown by every reader of the same command and arguments too (a sidebar after
   * a write elsewhere); a reader that keeps its order on purpose is refreshed only by its own.
   */
  refreshEverywhere: () => Promise<void>;
  /** After the person cancels a slow read: the next refresh starts at once, not behind it. */
  forget: () => void;
  /**
   * Changes the data in place, before the command would say so (a change already saved, or about
   * to be); a read still in flight is dropped, so it cannot bring back what this replaced.
   */
  // A method, so a read of one data type still passes where any read is taken (ViewPicker).
  mutate(update: (data: T) => T): void;
};

/**
 * Runs a command on mount, again when its arguments change, and on `refresh()`; a failure toasts.
 * Until it answers, the data is the last good reply to the same command and arguments, even from before a remount
 * (repliesOf), so a screen shown again never starts blank; superseded replies cannot replace it.
 */
export function useCommand<K extends CommandName>(
  name: K,
  ...args: CallArgs<K>
): CommandState<DataOf<K>> {
  return useRead({ toastMissing: true }, name, ...args);
}

/**
 * useCommand for a read whose `not_found` is a state the screen shows from `error` (today's note
 * not written yet, a map not made), as is what the company switched off: only another failure toasts.
 */
export function useOptional<K extends CommandName>(
  name: K,
  ...args: CallArgs<K>
): CommandState<DataOf<K>> {
  return useRead({ toastMissing: false }, name, ...args);
}

/** useCommand that reads only while `on`: for a read that another one's answer decides on. */
export function useCommandWhen<K extends CommandName>(
  on: boolean,
  name: K,
  ...args: CallArgs<K>
): CommandState<DataOf<K>> {
  return useRead({ toastMissing: true, on }, name, ...args);
}

function useRead<K extends CommandName>(
  { toastMissing, on = true }: { toastMissing: boolean; on?: boolean },
  name: K,
  ...args: CallArgs<K>
): CommandState<DataOf<K>> {
  const look = useLook();
  const client = useClient();
  const cached = repliesOf(client);
  // By value: a caller passes a fresh object each render.
  const key = JSON.stringify([name, args, use(CommandScope)]);
  const alertNew = useNewFailureAlert(key);
  const freshFor = use(FreshFor);
  const currentKey = useRef(key);
  useLayoutEffect(() => {
    currentKey.current = key;
  }, [key]);
  /** Raised by what a read still in flight must not replace. */
  const request = useRef(0);
  /** The loads asked for, and the last one whose reply shows. */
  const asked = useRef(0);
  const shown = useRef(0);
  const [state, setState] = useState<{
    key: string;
    data: DataOf<K> | undefined;
    error?: CommandError;
    busy: boolean;
  }>({
    key,
    data: cached.get(key) as DataOf<K> | undefined,
    busy: false,
  });
  // A reply another reader of the same read shares (refreshEverywhere) shows here too.
  const hear = useRef<(data: unknown) => void>(undefined);
  useEffect(() => {
    const heard = (data: unknown) => {
      request.current++;
      setState({ key, data: data as DataOf<K>, busy: false });
    };
    hear.current = heard;
    const all = readersOf(client, key);
    all.add(heard);
    return () => {
      all.delete(heard);
    };
  }, [client, key]);
  const tell = useCallback(
    (data: unknown) => {
      for (const other of readersOf(client, key)) if (other !== hear.current) other(data);
    },
    [client, key],
  );

  const load = useCallback(
    async (share: boolean) => {
      const during = request.current;
      const id = ++asked.current;
      setState((last) => ({
        key,
        data: last.key === key ? last.data : (cached.get(key) as DataOf<K> | undefined),
        error: last.key === key ? last.error : undefined,
        busy: true,
      }));
      const result = await look(name, ...(JSON.parse(key)[1] as CallArgs<K>));
      if (during !== request.current || key !== currentKey.current) return;
      // Each reply shows, though another load was asked for since: events may never pause.
      if (id < shown.current) return;
      shown.current = id;
      const busy = id !== asked.current;
      if (result.ok) {
        cached.set(key, result.data);
        repliedAtOf(client).set(key, Date.now());
        setState({ key, data: result.data, busy });
        if (share) tell(result.data);
        alertNew(undefined);
      } else {
        setState((last) => ({ ...last, error: result.error, busy }));
        if (toastMissing || !['not_found', 'managed_blocked'].includes(result.error.code))
          alertNew(result.error, cached.has(key));
      }
    },
    [look, alertNew, cached, client, name, key, toastMissing, tell],
  );
  const refresh = useCallback(() => load(false), [load]);
  const forget = useCallback(
    () => client.forgetLook(name, ...(JSON.parse(key)[1] as CallArgs<K>)),
    [client, name, key],
  );
  const refreshEverywhere = useCallback(() => load(true), [load]);

  const mutate = useCallback(
    (update: (data: DataOf<K>) => DataOf<K>) => {
      // The arguments changed since: the read in flight is another's, and must still land.
      if (key !== currentKey.current) {
        const last = cached.get(key) as DataOf<K> | undefined;
        if (last !== undefined) cached.set(key, update(last));
        return;
      }
      request.current++;
      setState((last) => {
        const shown = last.key === key ? last.data : (cached.get(key) as DataOf<K> | undefined);
        if (shown === undefined) return last;
        const data = update(shown);
        cached.set(key, data);
        return { key, data, busy: false };
      });
    },
    [cached, key],
  );

  // A machine that is back or was set up further may have changed, however fresh the reply was.
  const { reads } = usePlace();
  const lastReads = useRef(reads);
  useEffect(() => {
    if (!on) return;
    const at = repliedAtOf(client).get(key);
    const same = lastReads.current === reads;
    lastReads.current = reads;
    const fresh = same && freshFor > 0 && at !== undefined && Date.now() - at < freshFor;
    if (!fresh) void refresh();
    return () => {
      request.current++;
    };
  }, [on, refresh, client, key, freshFor, reads]);

  return {
    data: state.key === key ? state.data : (cached.get(key) as DataOf<K> | undefined),
    error: state.key === key ? state.error : undefined,
    busy: state.key === key && state.busy,
    refresh,
    refreshEverywhere,
    forget,
    mutate,
  };
}
