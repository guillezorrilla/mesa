import { canPost } from '@mesa/core/browser';

/**
 * Why a review of `project`, run by `agent`, may not post its comments (only Claude's may);
 * undefined when it may. An `agent` not read yet is undefined too, and none is null.
 */
export function noPost(project: string, agent: string | null | undefined) {
  if (canPost(agent)) return undefined;
  if (agent === undefined) return 'Loading project';
  return `Posting needs Claude; ${project} reviews with ${agent ?? 'no agent'}.`;
}
