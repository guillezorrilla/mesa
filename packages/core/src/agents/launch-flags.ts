import { z } from 'zod';
import { ANTIGRAVITY_MODES, CODEX_APPROVAL_POLICIES, CODEX_SANDBOXES } from './names.js';

/**
 * Each agent's native launch defaults (the profile config's `agents`), in that agent's own terms
 * and never translated between agents. Unset uses the agent's native config and emits nothing.
 */
export const LaunchDefaultsSchema = z
  .strictObject({
    claude: z.strictObject({ skipPermissions: z.boolean().optional() }).prefault({}),
    codex: z
      .strictObject({
        approvalPolicy: z.enum(CODEX_APPROVAL_POLICIES).optional(),
        sandbox: z.enum(CODEX_SANDBOXES).optional(),
        bypass: z.boolean().optional(),
      })
      .prefault({}),
    antigravity: z
      .strictObject({
        skipPermissions: z.boolean().optional(),
        mode: z.enum(ANTIGRAVITY_MODES).optional(),
        sandbox: z.boolean().optional(),
      })
      .prefault({}),
  })
  .prefault({});

/** A session's own model and effort (`mesa open --model --effort`), over the profile's defaults. */
export type SessionModel = { model?: string; effort?: string };
