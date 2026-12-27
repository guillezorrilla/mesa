export type InstructionStatus = {
  state: 'configured' | 'missing' | 'conflicting' | 'unsupported';
  reason: string;
  fix?: 'hooks update' | 'hooks install';
};
