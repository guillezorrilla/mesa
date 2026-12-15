import type { Agent } from '../agents/names.js';
import type { SkillRow } from './sync.js';

export type SkillInventoryRow = Omit<SkillRow, 'source'> & {
  id: string;
  path: string;
  scope: 'project' | 'global' | 'plugin' | 'mesa';
  source: 'mesa' | 'repo' | 'global' | 'plugin';
  providers: Agent[];
  supportFiles: string[];
  writable: boolean;
  readOnlyReason?: string;
  invalidReason?: string;
  conflicts: string[];
  disabledFor: Agent[];
  precedence: 'only-discovered-source' | 'provider-native';
};
