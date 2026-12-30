import { AGENT_LABELS, AGENT_NAMES } from '@mesa/core/browser';
import {
  Bell,
  Bot,
  Building2,
  Cable,
  FileCode,
  FolderGit2,
  GitBranch,
  Keyboard,
  type LucideIcon,
  Server,
  Settings,
  Share2,
  SlidersHorizontal,
  Smartphone,
  Sparkles,
  SquareTerminal,
} from 'lucide-react';

export type SettingsCategory =
  | 'general'
  | 'organization'
  | 'sessions'
  | 'terminal'
  | 'files'
  | 'git'
  | 'projects'
  | 'notifications'
  | 'agents'
  | 'connections'
  | 'machines'
  | 'phone'
  | 'sharing'
  | 'library'
  | 'decisions'
  | 'advanced';

/** The setting categories in order, with Connections and Smarter decisions; each lists the sections Mesa has settings for. */
export const CATEGORIES: {
  id: SettingsCategory;
  label: string;
  icon: LucideIcon;
  sections: readonly (readonly [string, string])[];
}[] = [
  {
    id: 'general',
    label: 'General',
    icon: Settings,
    sections: [
      ['application', 'Application'],
      ['vault', 'Vault'],
      ['appearance', 'Appearance'],
      ['status-bar', 'Status bar'],
      ['terminal-palette', 'Terminal palette'],
      ['accessibility', 'Accessibility'],
      ['doctor', 'Doctor'],
    ],
  },
  {
    id: 'organization',
    label: 'Organization',
    icon: Building2,
    sections: [
      ['company', 'Company'],
      ['set', 'What it sets'],
      ['guide', 'For a company'],
    ],
  },
  {
    id: 'sessions',
    label: 'Sessions',
    icon: SquareTerminal,
    sections: [
      ['defaults', 'Defaults'],
      ['names', 'Names'],
      ['logs', 'Session logs'],
      ['status-line', 'Status line'],
      ['reviews', 'PR reviews'],
      ['saved-prompts', 'Saved Prompts'],
    ],
  },
  {
    id: 'terminal',
    label: 'Terminal',
    icon: Keyboard,
    sections: [
      ['terminal', 'Terminal'],
      ['input', 'Input & Shortcuts'],
    ],
  },
  {
    id: 'files',
    label: 'Files',
    icon: FileCode,
    sections: [
      ['files-open', 'Opening files'],
      ['files-editor', "Mesa's editor"],
    ],
  },
  {
    id: 'git',
    label: 'Git & Worktrees',
    icon: GitBranch,
    sections: [
      ['worktrees', 'Worktrees'],
      ['scripts', 'Scripts'],
      ['cleanup', 'Cleanup'],
    ],
  },
  {
    id: 'projects',
    label: 'Projects',
    icon: FolderGit2,
    sections: [
      ['project', 'Project'],
      ['project-files', 'Files'],
      ['project-terminal', 'Terminal'],
      ['project-worktrees', 'Worktrees'],
      ['project-scripts', 'Scripts'],
    ],
  },
  {
    id: 'notifications',
    label: 'Notifications',
    icon: Bell,
    sections: [
      ['notification-center', 'Notification Center'],
      ['session-events', 'Session Events'],
    ],
  },
  {
    id: 'agents',
    label: 'Coding Agents',
    icon: Bot,
    sections: [
      ['overview', 'Overview'],
      ...AGENT_NAMES.map((agent) => [agent, AGENT_LABELS[agent]] as const),
      ['headless', 'Headless runs'],
    ],
  },
  {
    id: 'connections',
    label: 'Connections',
    icon: Cable,
    sections: [['sources', 'Sources']],
  },
  {
    id: 'machines',
    label: 'Machines',
    icon: Server,
    sections: [['machines', 'Your machines']],
  },
  {
    id: 'phone',
    label: 'Phone',
    icon: Smartphone,
    sections: [
      ['pairing', 'Pairing'],
      ['pushes', 'Pushes'],
    ],
  },
  {
    id: 'sharing',
    label: 'Sharing',
    icon: Share2,
    sections: [
      ['sharing', 'Sharing'],
      ['store', 'Store'],
      ['shares', 'Shared sessions and API requests'],
    ],
  },
  {
    id: 'library',
    label: 'Company library',
    icon: Building2,
    sections: [['library', 'Shared skills']],
  },
  {
    id: 'decisions',
    label: 'Smarter decisions',
    icon: Sparkles,
    sections: [['models', 'Decision models']],
  },
  {
    id: 'advanced',
    label: 'Advanced',
    icon: SlidersHorizontal,
    sections: [
      ['decisions', 'Decisions'],
      ['data', 'Data'],
    ],
  },
];
