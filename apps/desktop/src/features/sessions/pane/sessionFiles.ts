import { createContext } from 'react';
import type { FileTarget } from '@/features/files/tabs/tab';
import type { OpenWay } from '@/features/files/useOpenFile';

/** What opens a session's files, each from its own worktree, and the web addresses it names. */
export type SessionFiles = {
  /** The session selected, whose chat shows. */
  session?: string;
  /** Opens a file known by its path, beside its session or in the person's own editor. */
  open: (session: string, file: Omit<FileTarget, 'checkout'>, way?: OpenWay) => void;
  /** Opens the file `text` names in a terminal or a chat; a text that names none does nothing. */
  follow: (text: string, way?: OpenWay, session?: string) => Promise<void>;
  /** Shows an HTML file known by its path as its page, beside its session. */
  preview: (session: string, path: string) => void;
  /** Shows the HTML file `text` names in the chat of the session selected. */
  previewNamed: (text: string) => Promise<void>;
  /** Opens a web address where the setting says. */
  web: (url: string) => void;
};

/** None where no session is around: a path is plain text there. */
export const SessionFilesContext = createContext<SessionFiles | undefined>(undefined);
