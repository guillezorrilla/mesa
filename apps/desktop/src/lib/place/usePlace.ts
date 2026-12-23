import type { MachineList } from '@mesa/core';
import { createContext, useContext } from 'react';
import type { MachineStatus, NotificationTarget } from '../bridge/platform';
import type { Client } from '../client';

/** The place the window shows: this Mac, or one machine in its stead (ADR-0048). */
export type Place = {
  /** None is this Mac. */
  machine?: string;
  status?: MachineStatus;
  /** Whether what is asked reaches it; always, on this Mac. */
  live: boolean;
  /** Raised each time the connection is back, so what was read before is read again. */
  back: number;
  /** When the last answer came, while it is not live. */
  readAt?: number;
  /** The machines this Mac knows. */
  known?: MachineList;
  refreshKnown: () => Promise<void>;
  /** This Mac's own Mesa, whatever the window shows. None in a screen rendered on its own. */
  mac?: Client;
  /** Shows a machine, or this Mac with none; then opens `target` there. */
  show: (machine?: string, target?: NotificationTarget) => void;
  /** What the place was shown to open, once. */
  takeTarget: () => NotificationTarget | undefined;
  /** Tries the connection now. */
  connect: () => void;
  /** Opens the Add machine dialog. */
  add: () => void;
};

export const THIS_MAC: Place = {
  live: true,
  back: 0,
  refreshKnown: async () => {},
  show: () => {},
  takeTarget: () => undefined,
  connect: () => {},
  add: () => {},
};

/** A screen rendered on its own is on this Mac. */
export const PlaceContext = createContext<Place>(THIS_MAC);

export const usePlace = () => useContext(PlaceContext);
