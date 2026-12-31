import type { AgentPrompt, PromptChoice } from '../../agents/prompt.js';

// The permission or question a session's agent waits on (CONTEXT.md, Pending prompt), read from
// its last hook event and its pane's tail by its agent's reader (AGENTS[agent].prompt).

/** One answer a pending prompt offers. */
export type PromptOption = Omit<PromptChoice, 'keys'>;

/** One question of a prompt that asks several, or that takes several choices. */
export type PromptQuestion = {
  question: string;
  /** It takes any number of its options, and a typed answer beside them. */
  multi: boolean;
  options: PromptOption[];
};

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
      /**
       * What it asks to change in the file, as a diff's lines, cut when long: `added` and `removed`
       * count them all. With `all`, it replaces every match in the file. Chat sessions only.
       */
      edit?: { added: number; removed: number; hunk: string[]; all: boolean };
      options: PromptOption[];
      /** It takes a typed answer too (`mesa answer --text`). */
      freeText: boolean;
      /**
       * Its questions in order, when it asks several or one that takes several choices; its own
       * `options` are then empty, and each question takes a typed answer too.
       */
      questions?: PromptQuestion[];
    }
  | { status: 'unsupported'; session: string; reason: string };
