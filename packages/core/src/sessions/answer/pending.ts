import type { AgentPrompt, PromptChoice } from '../../agents/prompt.js';

// The permission or question a session's agent waits on (CONTEXT.md, Pending prompt), read from
// its last hook event and its pane's tail by its agent's reader (AGENTS[agent].prompt).

/** One answer a pending prompt offers. */
export type PromptOption = Omit<PromptChoice, 'keys'>;

/** What `mesa prompt` prints: the prompt with its answers, or why Mesa cannot answer it. */
export type PendingPrompt =
  | {
      status: 'pending';
      session: string;
      /** Names this prompt: an answer given for another one is refused as stale. */
      id: string;
      kind: AgentPrompt['kind'];
      tool?: string;
      summary: string;
      /** The plan it asks to start on, as Markdown (Claude Code's ExitPlanMode). */
      plan?: string;
      options: PromptOption[];
      /** It takes a typed answer too (`mesa answer --text`). */
      freeText: boolean;
    }
  | { status: 'unsupported'; session: string; reason: string };
