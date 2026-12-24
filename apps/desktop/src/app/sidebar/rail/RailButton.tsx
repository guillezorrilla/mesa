import type { ComponentProps } from 'react';
import { Button } from '@/components/ui/button';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { cn } from '@/lib/utils';

/** One square of the rail: `label` names it for readers and in the tooltip beside it. */
export function RailButton({
  label,
  current,
  className,
  ...props
}: { label: string; current?: boolean } & Omit<
  ComponentProps<typeof Button>,
  'variant' | 'size' | 'aria-label'
>) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <Button
          type="button"
          variant="ghost"
          size="icon-sm"
          aria-label={label}
          aria-current={current ? 'page' : undefined}
          className={cn(
            'relative text-muted-foreground hover:text-foreground aria-[current=page]:bg-accent aria-[current=page]:text-foreground',
            className,
          )}
          {...props}
        />
      </TooltipTrigger>
      <TooltipContent side="right">{label}</TooltipContent>
    </Tooltip>
  );
}
