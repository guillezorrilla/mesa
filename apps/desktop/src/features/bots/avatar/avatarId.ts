import { nameHash } from '@/lib/text/nameColor';
import { ANIMALS, type Animal, isAnimal } from './animalArt';

/** The tile colours of `mesa bots avatars`, each one of the theme's chart series (style.css). */
export const TILES = {
  blue: 1,
  orange: 2,
  green: 6,
  pink: 5,
  purple: 7,
  yellow: 4,
  teal: 3,
  red: 8,
} as const;
export type Tile = keyof typeof TILES;

/** A tile colour at full strength, as the picker shows it. */
export const tileColor = (tile: Tile) => `var(--series-${TILES[tile]})`;

/** The avatar of a bot none was chosen for. */
export const DEFAULT_AVATAR = 'cat-blue';

/**
 * An avatar id's two parts (`fox-blue`). The CLI sends only ids it knows; one this app does not
 * draw shows as one of its own animals, the same each time.
 */
export function avatarParts(id: string): { animal: Animal; tile: Tile } {
  const [animal = '', tile = ''] = id.split('-');
  return {
    animal: isAnimal(animal) ? animal : (ANIMALS[nameHash(id) % ANIMALS.length] as Animal),
    tile: Object.hasOwn(TILES, tile) ? (tile as Tile) : 'blue',
  };
}
