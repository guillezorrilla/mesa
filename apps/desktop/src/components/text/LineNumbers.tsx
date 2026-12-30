import { cn } from '@/lib/utils';

/** The number of each line of `text`, in a column beside it that has its font and line height. */
export const LineNumbers = ({ text, className }: { text: string; className?: string }) => (
  <pre aria-hidden className={cn('select-none px-3 text-right text-muted-foreground', className)}>
    {text
      .split('\n')
      .map((_, i) => i + 1)
      .join('\n')}
  </pre>
);
