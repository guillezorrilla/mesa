export type ConversationHit = {
  agent: 'claude' | 'codex';
  id: string;
  cwd: string;
  role: 'user' | 'assistant';
  at?: string;
  excerpt: string;
};
export type ConversationSearch = {
  hits: ConversationHit[];
  filesSearched: number;
  truncated: boolean;
  unsupported: { agent: 'antigravity'; reason: string }[];
};
