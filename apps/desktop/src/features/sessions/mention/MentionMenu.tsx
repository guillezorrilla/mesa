import { File } from 'lucide-react';
import { BotAvatar } from '@/features/bots/avatar/BotAvatar';
import { ComposerMenu } from '../chat/composer/ComposerMenu';
import type { Mention } from './useMentionMenu';

/** The `@` menu above the composer: the bots, and the project's files. */
export function MentionMenu(props: {
  groups: { label: string; items: Mention[] }[];
  active: Mention | undefined;
  onPick: (mention: Mention) => void;
}) {
  return (
    <ComposerMenu
      {...props}
      label="Bots and files"
      keyOf={({ name, avatar }) => `${avatar ? 'bot' : 'file'}:${name}`}
    >
      {({ name, avatar }) => (
        <>
          {avatar ? <BotAvatar avatar={avatar} size={16} /> : <File aria-hidden />}
          <span className="truncate" title={name}>
            {name}
          </span>
        </>
      )}
    </ComposerMenu>
  );
}
