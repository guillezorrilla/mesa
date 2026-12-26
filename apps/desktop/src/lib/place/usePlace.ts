import type { CloudId, MachineList } from '@mesa/core';
import { createContext, type RefObject, use } from 'react';
import type { MachineStatus, NotificationTarget } from '../bridge/platform';
import type { Client } from '../client';

/** The place the window shows: this Mac, or one machine in its stead (ADR-0048). */
export type Place = {
  /** None is this Mac. */
  machine?: string;
  status?: MachineStatus;
  /** Whether it is connected and its sessions were read since; always, on this Mac. */
  live: boolean;
  /** Raised each time the connection is back. */
  back: number;
  /** Raised with `back`, and when a step of its setup was done, so what was read before is read again. */
  reads: number;
  /** When the last answer came, while it is not live. */
  readAt?: number;
  /** The machines this Mac knows. */
  known?: MachineList;
  refreshKnown: () => Promise<void>;
  /** A step of a machine's setup was done: what the window read of it is read again. */
  changed: (name: string) => void;
  /** This Mac's own Mesa, whatever the window shows. None in a screen rendered on its own. */
  mac?: Client;
  /** Shows a machine, or this Mac with none; then opens `target` there. */
  show: (machine?: string, target?: NotificationTarget) => void;
  /** What the place was shown to open, once. */
  takeTarget: () => NotificationTarget | undefined;
  /** Set while leaving would lose something: asks first, then runs what it is given. */
  guard: RefObject<((go: () => void) => void) | undefined>;
  /** Tries the connection now. */
  connect: () => void;
  /** Opens the Add machine dialog. */
  add: () => void;
  /** Goes on with a machine at a cloud that was not finished. */
  finish: (name: string, cloud: CloudId) => void;
  /** Opens a connected machine's page: its agents, and the work that goes to it. */
  work: (name: string) => void;
  /** Opens a machine's sign-ins to where its projects have their code; `also` is one that is not there yet. */
  code: (name: string, also?: string) => void;
  /** Opens the undo of what was copied to a machine. */
  undo: (name: string) => void;
};

export const THIS_MAC: Place = {
  live: true,
  back: 0,
  reads: 0,
  refreshKnown: async () => {},
  changed: () => {},
  show: () => {},
  takeTarget: () => undefined,
  guard: { current: undefined },
  connect: () => {},
  add: () => {},
  finish: () => {},
  work: () => {},
  code: () => {},
  undo: () => {},
};

/** This Mac, whatever the window shows, with what `place` knows of it. */
export const aboutMac = ({ mac, known, refreshKnown, changed }: Place): Place => ({
  ...THIS_MAC,
  mac,
  known,
  refreshKnown,
  changed,
});

/** A screen rendered on its own is on this Mac. */
export const PlaceContext = createContext<Place>(THIS_MAC);

export const usePlace = () => use(PlaceContext);
