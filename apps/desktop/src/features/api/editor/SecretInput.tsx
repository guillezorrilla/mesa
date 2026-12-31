import { Eye, EyeOff } from 'lucide-react';
import { type ComponentProps, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { Input } from '@/components/ui/input';
import { cn } from '@/lib/utils';

/** A masked field the person can uncover to check what they typed. */
export function SecretInput({ className, ...props }: ComponentProps<typeof Input>) {
  const [shown, show] = useState(false);
  return (
    <div className="relative">
      <Input
        type={shown ? 'text' : 'password'}
        autoComplete="new-password"
        spellCheck={false}
        className={cn('pr-9 focus-visible:transition-none', className)}
        {...props}
      />
      <IconButton
        icon={shown ? EyeOff : Eye}
        label={shown ? 'Hide value' : 'Show value'}
        size="icon-xs"
        className="absolute inset-y-0 right-1.5 my-auto"
        onClick={() => show(!shown)}
      />
    </div>
  );
}
