import { Braces, File, FileCode, FileText, type LucideIcon } from 'lucide-react';

/** A file's icon and tone, by its extension. */
const FILE_ICONS: [RegExp, LucideIcon, string][] = [
  [/\.jsonc?$/i, Braces, 'text-state-waiting'],
  [/\.(md|mdx|txt)$/i, FileText, 'text-state-working'],
  [/\.(c|m)?[jt]sx?$/i, FileCode, 'text-state-working'],
];
export const fileIcon = (path: string): [LucideIcon, string] => {
  const [, icon, tone] = FILE_ICONS.find(([pattern]) => pattern.test(path)) ?? [];
  return icon && tone ? [icon, tone] : [File, 'text-muted-foreground'];
};
