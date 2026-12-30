import { ChevronDown } from 'lucide-react';
import type { ComponentProps, ReactNode } from 'react';
import { cn } from '@/lib/utils';
import { Button } from '../ui/button';
import { DropdownMenu, DropdownMenuContent, DropdownMenuTrigger } from '../ui/dropdown-menu';

/** A button that does the usual thing, joined to a chevron whose menu (`menu`) holds the rest. */
export function SplitButton(props: {
  children: ReactNode;
  onClick?: () => void;
  /** `submit` sends the form it is in. */
  type?: 'submit';
  /** Names the chevron for readers. */
  menuLabel: string;
  menu: ReactNode;
  size?: ComponentProps<typeof Button>['size'];
  variant?: 'default' | 'outline';
  disabled?: boolean;
  /** Only the usual thing is off; the menu still opens. */
  blocked?: boolean;
  /** As wide as its place. */
  wide?: boolean;
  testId?: string;
  menuTestId?: string;
}) {
  const { size = 'sm', variant = 'default' } = props;
  return (
    <div className="flex">
      <Button
        type={props.type ?? 'button'}
        size={size}
        variant={variant}
        className={cn('rounded-r-none', props.wide && 'min-w-0 flex-1')}
        disabled={props.disabled || props.blocked}
        data-testid={props.testId}
        onClick={props.onClick}
      >
        {props.children}
      </Button>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button
            size={size}
            variant={variant}
            aria-label={props.menuLabel}
            data-testid={props.menuTestId}
            disabled={props.disabled}
            className={
              variant === 'outline'
                ? 'rounded-l-none border-l-0 px-1'
                : 'rounded-l-none border-l border-l-primary-foreground/20 px-2'
            }
          >
            <ChevronDown aria-hidden />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">{props.menu}</DropdownMenuContent>
      </DropdownMenu>
    </div>
  );
}
