import { Braces, File, FileCode, FileImage, FileText, type LucideIcon } from 'lucide-react';

const ICONS: [RegExp, LucideIcon, string][] = [
  [/\.(md|mdx|txt)$/i, FileText, 'text-state-working'],
  [/\.jsonc?$/i, Braces, 'text-muted-foreground'],
  [/\.(c|m)?[jt]sx?$/i, FileCode, 'text-muted-foreground'],
  [/\.(png|jpe?g|gif|webp|svg|ico|heic)$/i, FileImage, 'text-muted-foreground'],
];

/** The tree's icon and tone for a file, by its extension. */
export const fileIcon = (path: string): [LucideIcon, string] => {
  const [, icon, tone] = ICONS.find(([pattern]) => pattern.test(path)) ?? [];
  return icon && tone ? [icon, tone] : [File, 'text-muted-foreground'];
};
