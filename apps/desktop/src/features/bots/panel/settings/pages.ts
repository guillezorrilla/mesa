/** A page of a bot's settings. */
export type SettingsPage = keyof typeof PAGE_TITLES;
/** What the settings show: their list, or one page of it. */
export type SettingsView = 'all' | SettingsPage;

export const PAGE_TITLES = {
  about: 'Name and purpose',
  project: 'Project',
  model: 'Agent and model',
  permissions: 'Permissions',
  workers: 'Workers',
  advisor: 'Advisor',
  memory: 'Memory',
  schedule: 'Schedule',
  connectors: 'Where it can be asked',
  askers: 'Who can ask it',
  apps: 'Apps it can use',
  others: 'Other bots',
  skills: 'Skills',
  notices: 'Notifications',
} as const;
