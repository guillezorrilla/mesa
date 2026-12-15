import type { Agent } from '../agents/names.js';

export type InstructionRow = {
  id: string;
  name: string;
  path: string;
  scope: 'project' | 'global' | 'plugin';
  providers: Agent[];
  writable: boolean;
  readOnlyReason?: string;
};
