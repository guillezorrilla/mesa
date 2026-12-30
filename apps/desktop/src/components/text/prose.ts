import { cn } from '@/lib/utils';

/** How rendered Markdown reads: a vault note, a skill, a dashboard. */
export const PROSE =
  'min-w-0 space-y-3 break-words text-sm leading-6 [&_blockquote]:border-l-2 [&_blockquote]:pl-3 [&_blockquote]:text-muted-foreground [&_code]:font-mono [&_code]:text-xs [&_h1]:text-lg [&_h1]:font-semibold [&_h2]:text-base [&_h2]:font-semibold [&_h3]:font-semibold [&_ol]:list-decimal [&_ol]:pl-5 [&_pre]:overflow-auto [&_pre]:rounded-md [&_pre]:bg-muted [&_pre]:p-3 [&_td]:border-t [&_td]:py-1 [&_td]:pr-4 [&_th]:py-1 [&_th]:pr-4 [&_th]:text-left [&_ul]:list-disc [&_ul]:pl-5';

/** The same a step larger, for reading at length, with tables and code chips: a chat, a file. */
export const READING = cn(
  PROSE,
  'w-full text-[15px] text-foreground/85 leading-6 [&_strong]:font-semibold [&_strong]:text-foreground [&_li]:marker:text-muted-foreground [&_:not(pre)>code]:box-decoration-clone [&_:not(pre)>code]:rounded-md [&_:not(pre)>code]:border [&_:not(pre)>code]:bg-muted/60 [&_:not(pre)>code]:px-1.5 [&_:not(pre)>code]:py-0.5 [&_:not(pre)>code]:text-[13px] [&_:not(pre)>code]:text-foreground [&_pre_code]:text-[13px] [&_h1]:mt-6 [&_h2]:mt-6 [&_h3]:mt-5 [&_li]:mt-1 [&_table]:w-full [&_tbody_tr:last-child]:border-0 [&_td]:py-2 [&_td]:pr-6 [&_td]:align-top [&_th]:py-2 [&_th]:pr-6 [&_th]:text-left [&_th]:font-medium [&_th]:whitespace-nowrap [&_tr]:border-b',
);

/** Beside either: a new line in the text is one, as where it was written. */
export const NEW_LINES =
  '[&_br]:hidden [&_:is(p,li:not(:has(>:is(p,ul,ol,pre,input))))]:whitespace-pre-line';
