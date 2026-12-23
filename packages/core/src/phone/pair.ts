export type PairStart = { pairingId: string; qr: string; expiresAt: string };
export type PhoneStatus = {
  paired: boolean;
  pairingId?: string;
  since?: string;
  phoneLastSeen?: string;
  /** A QR is out and no phone has proved it yet; it lapses at `expiresAt`. */
  pending?: boolean;
  expiresAt?: string;
  /** Paired: whether the listener that answers the phone is loaded (ADR-0027). */
  listening?: boolean;
  /** Paired: the Mesa version the running listener runs (#1133). */
  listenerVersion?: string;
  /** Paired: the listener still runs another version than this Mesa's after a restart. */
  listenerOutdated?: true;
  /** Paired, but the company lets nothing reach it: why, and what to do. */
  refused?: string;
};
