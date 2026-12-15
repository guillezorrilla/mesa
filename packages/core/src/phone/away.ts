// Whether the person is away from the Mac (#1016), as orca gates its phone pushes
// (docs/spikes/orca-comparison.md, Notifications): the Mac has sat idle for a while, or its
// screen is locked.
import { z } from 'zod';

/** When the paired phone gets a push: only while away, always, or never (`phone.push`). */
export const PHONE_PUSH_MODES = ['away', 'always', 'never'] as const;
export type PhonePushMode = (typeof PHONE_PUSH_MODES)[number];

/** How Settings names each mode. */
export const PHONE_PUSH_LABELS: Record<PhonePushMode, string> = {
  away: 'When away',
  always: 'Always',
  never: 'Never',
};

/**
 * The `phone` settings' fields without their defaults: the config adds those, and the phone's
 * `pushes` call sets any of them.
 */
export const PHONE_PUSH_FIELDS = {
  push: z.enum(PHONE_PUSH_MODES),
  /** Minutes the Mac must sit idle before `away` pushes. */
  awayAfter: z.number().int().min(1).max(240),
  /** Whether a finished turn pushes too; questions and permissions always do. */
  finished: z.boolean(),
};
