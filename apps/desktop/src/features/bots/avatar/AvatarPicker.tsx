import { Pencil } from 'lucide-react';
import { RadioGroup } from 'radix-ui';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { ANIMALS } from './animalArt';
import { avatarParts, TILES, type Tile, tileColor } from './avatarId';
import { BotAvatar } from './BotAvatar';

const CHOICE =
  'rounded-lg outline-none focus-visible:ring-[3px] focus-visible:ring-ring/80 data-[state=checked]:outline-2 data-[state=checked]:outline-ring data-[state=checked]:outline-offset-2';

/** The twelve animals and the eight colours, each a radio group: arrows move in one, Tab between. */
export function AvatarPicker(props: { avatar: string; onPick: (avatar: string) => void }) {
  const { animal, tile } = avatarParts(props.avatar);
  return (
    <div className="space-y-3">
      <p className="font-medium text-sm">Choose an animal</p>
      <RadioGroup.Root
        aria-label="Animal"
        value={animal}
        onValueChange={(next) => props.onPick(`${next}-${tile}`)}
        className="grid grid-cols-4 gap-3"
      >
        {ANIMALS.map((name) => (
          <RadioGroup.Item
            key={name}
            value={name}
            aria-label={name}
            title={name}
            className={`size-16 ${CHOICE}`}
          >
            <BotAvatar avatar={`${name}-${tile}`} size={64} />
          </RadioGroup.Item>
        ))}
      </RadioGroup.Root>
      <div className="flex items-center gap-3 border-t pt-3">
        <span className="text-muted-foreground text-sm">Colour</span>
        <RadioGroup.Root
          aria-label="Colour"
          value={tile}
          onValueChange={(next) => props.onPick(`${animal}-${next}`)}
          className="flex gap-2.5"
        >
          {(Object.keys(TILES) as Tile[]).map((name) => (
            <RadioGroup.Item
              key={name}
              value={name}
              aria-label={name}
              title={name}
              className={`size-5 ${CHOICE} rounded-full`}
              style={{ backgroundColor: tileColor(name) }}
            />
          ))}
        </RadioGroup.Root>
      </div>
    </div>
  );
}

/** A bot's avatar in a dialog, with a pencil that opens the picker over it. */
export function AvatarButton(props: {
  avatar: string;
  size: 64 | 96;
  onPick: (avatar: string) => void;
}) {
  return (
    // Modal, so the picker works inside the dialog that holds it.
    <Popover modal>
      <PopoverTrigger asChild>
        <button
          type="button"
          aria-label="Change the avatar"
          className="relative shrink-0 self-start rounded-lg outline-none focus-visible:ring-[3px] focus-visible:ring-ring/80"
        >
          <BotAvatar avatar={props.avatar} size={props.size} />
          <span className="absolute -right-2 -bottom-2 flex size-6 items-center justify-center rounded-full border bg-card">
            <Pencil aria-hidden className="size-3" />
          </span>
        </button>
      </PopoverTrigger>
      <PopoverContent align="start" className="w-auto">
        <AvatarPicker avatar={props.avatar} onPick={props.onPick} />
      </PopoverContent>
    </Popover>
  );
}
