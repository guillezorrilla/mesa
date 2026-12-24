import {
  Braces,
  File,
  FileChartColumn,
  FileCode,
  FileImage,
  FileMusic,
  FilePlay,
  FileSpreadsheet,
  FileText,
  type LucideIcon,
  NotebookText,
} from 'lucide-react';
import { type Drawn, drawnAs } from '../drawnAs';

const ICONS: [RegExp, LucideIcon, string][] = [
  [/\.(md|mdx|txt)$/i, FileText, 'text-state-working'],
  [/\.jsonc?$/i, Braces, 'text-muted-foreground'],
  [/\.(c|m)?[jt]sx?$/i, FileCode, 'text-muted-foreground'],
  [/\.(png|jpe?g|gif|webp|svg|ico|heic)$/i, FileImage, 'text-muted-foreground'],
  [/\.pdf$/i, FileText, 'text-muted-foreground'],
  [/\.(mp3|wav|ogg|m4a|aac|flac)$/i, FileMusic, 'text-muted-foreground'],
  [/\.(mp4|mov|webm)$/i, FilePlay, 'text-muted-foreground'],
];

/** Of the text files that are drawn, those with an icon of their own. */
const DRAWN: Partial<Record<Drawn, LucideIcon>> = {
  table: FileSpreadsheet,
  diagram: FileChartColumn,
  notebook: NotebookText,
};

/** The tree's icon and tone for a file, by its extension. */
export const fileIcon = (path: string): [LucideIcon, string] => {
  const drawn = DRAWN[drawnAs(path) ?? 'markdown'];
  if (drawn) return [drawn, 'text-muted-foreground'];
  const [, icon, tone] = ICONS.find(([pattern]) => pattern.test(path)) ?? [];
  return icon && tone ? [icon, tone] : [File, 'text-muted-foreground'];
};
