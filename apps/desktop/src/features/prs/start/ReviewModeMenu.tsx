import type { ReviewMode } from '@mesa/core';
import { REVIEW_WAYS } from '@mesa/core/browser';
import { type LucideIcon, Send, SquarePen } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import {
  DropdownMenuCheckboxItem,
  DropdownMenuItem,
  DropdownMenuSeparator,
} from '@/components/ui/dropdown-menu';
import { cn } from '@/lib/utils';

/**
 * The two ways a review can leave its comments, the project's usual one marked: picking one starts
 * the review that way, and with the tick keeps it as the usual one. The tick goes with the menu, so
 * it is off each time the menu opens.
 */
export function ReviewModeMenu(props: {
  usual?: ReviewMode;
  /** The provider the comments go on: GitHub or Bitbucket. */
  host: string;
  /** Why posting is off; none when it is offered. */
  noPost?: string;
  onPick: (mode: ReviewMode, always: boolean) => void;
  /** What else the menu offers, last. */
  more?: ReactNode;
}) {
  const [always, setAlways] = useState(false);
  const way = (mode: ReviewMode) => ({
    testId: `review-mode-${mode}`,
    title: REVIEW_WAYS[mode].title,
    usual: props.usual === mode,
    onPick: () => props.onPick(mode, always),
  });
  return (
    <div className="w-80">
      <Way {...way('drafts')} icon={SquarePen} text={REVIEW_WAYS.drafts.text(props.host)} />
      <Way
        {...way('post')}
        icon={Send}
        text={props.noPost ?? REVIEW_WAYS.post.text(props.host)}
        disabled={Boolean(props.noPost)}
      />
      <DropdownMenuSeparator />
      <DropdownMenuCheckboxItem
        data-testid="review-mode-always"
        // A box around the tick, so an empty one reads as one to tick.
        className="before:absolute before:left-2 before:size-4 before:rounded-sm before:border before:border-muted-foreground"
        checked={always}
        onCheckedChange={setAlways}
        // The tick is for the pick that follows, so the menu stays open.
        onSelect={(event) => event.preventDefault()}
      >
        Do this every time in this project
      </DropdownMenuCheckboxItem>
      {props.more && <DropdownMenuSeparator />}
      {props.more}
    </div>
  );
}

function Way(props: {
  testId: string;
  icon: LucideIcon;
  title: string;
  text: string;
  usual: boolean;
  disabled?: boolean;
  onPick: () => void;
}) {
  return (
    <DropdownMenuItem
      data-testid={props.testId}
      // Off, its text says why, so only the name fades.
      className="items-start data-[disabled]:opacity-100"
      disabled={props.disabled}
      onSelect={props.onPick}
    >
      <props.icon aria-hidden className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
      <span className="min-w-0">
        <span className={cn('font-medium', props.disabled && 'opacity-50')}>{props.title}</span>
        {props.usual && <span className="ml-2 text-muted-foreground text-xs">usual here</span>}
        <span className="block text-muted-foreground text-xs">{props.text}</span>
      </span>
    </DropdownMenuItem>
  );
}
