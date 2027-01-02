/** One page of a bot's settings. */
export type SettingsPage = keyof typeof PAGE_TITLES;
/** What the settings show: their list, or one page of it. */
export type SettingsView = 'all' | SettingsPage;

export const PAGE_TITLES = {
  about: 'Name and purpose',
  project: 'Project',
  model: 'Agent and model',
  permissions: 'Permissions',
  workers: 'Workers',
  budget: 'Weekly budget',
  advisor: 'Advisor',
  memory: 'Memory',
  branch: 'Branch prefix',
  sessions: 'Sessions list',
  schedule: 'Schedule',
  connectors: 'Connectors',
  apps: 'Apps',
  askers: 'Who can ask',
  others: 'Other bots',
  skills: 'Skills',
  notifications: 'Notifications',
} as const;
