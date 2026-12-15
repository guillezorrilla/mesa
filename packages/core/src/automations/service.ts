import type { AutomationState } from './state.js';

/** The scheduler's state and its launchd job, as `mesa automations status` answers. */
export type AutomationStatus = AutomationState & {
  label: string;
  plist: string;
  loaded: boolean;
  pid?: number;
};
