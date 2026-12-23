import type { ReactNode } from 'react';
import { PersonAvatar } from '@/components/figures/PersonAvatar';
import { Muted } from '@/components/text/Muted';
import { useMatches } from '@/features/settings/useMatches';

/** Whom the company knows on this Mac, or that it knows nobody yet; `children` are its buttons. */
export function PersonRow(props: {
  avatar?: string | undefined;
  title: string;
  text: string;
  children?: ReactNode;
}) {
  const { avatar, title, text } = props;
  const matches = useMatches(`person sign in out ${title} ${text}`);
  return (
    <div
      data-setting-row
      data-testid="person-row"
      hidden={!matches}
      className="flex items-center gap-3 rounded-lg border bg-card/60 px-4 py-3 [&[hidden]]:hidden"
    >
      <PersonAvatar name={avatar} className="size-8 text-xs" />
      <div className="min-w-0 flex-1">
        <p className="truncate text-sm">{title}</p>
        <Muted size="xs">{text}</Muted>
      </div>
      {props.children}
    </div>
  );
}
