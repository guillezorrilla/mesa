// Handing a checkout's problem (a failed pre-commit hook, a conflict) to an agent: the one owner
// of which session gets it, and of sending it there or starting one with it as its goal. Mesa
// never edits the checkout's files itself.

export type AgentHandoff = { session: string; how: 'sent' | 'started' };
