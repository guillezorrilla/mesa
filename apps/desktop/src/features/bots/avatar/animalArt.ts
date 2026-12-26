import type { PixelMap } from '@/components/figures/PixelSprite';

// The bots' animals, drawn for Mesa in the Office's pixel style: the one place they are drawn,
// for the avatars (BotAvatar) and for a bot's head in the Office (characterArt.ts). Each is the
// left half of a head of 16 by 16 pixels, mirrored. 'K' is the outline, 'a' and 'b' the fur and
// its marks; every other letter is the face, which the back of the head leaves out.

const INK = '#221a1c';

const HALVES = {
  cat: {
    palette: { a: '#e39a4a', b: '#b96f2b', p: '#e58d8d', w: '#fbe3c8', n: '#c9566b' },
    half: [
      '.K......',
      'KaK.....',
      'KbaK....',
      'KbbaKKKK',
      'KbaaaaaK',
      'Kaaabaab',
      'Kaaabaab',
      'Kaaaaaaa',
      'Kaaeaaaa',
      'Kaaeaaaa',
      'Kaaaaaan',
      'Kbaaawww',
      'Kaaaawww',
      'Kbaaaaww',
      '.KKaaaaa',
      '...KKKKK',
    ],
  },
  owl: {
    palette: { a: '#7d5a3f', b: '#5c3f2b', c: '#f3e2c4', y: '#eda83a' },
    half: [
      'KK......',
      'KbKK....',
      'KbbbKKKK',
      'Kabbbbbb',
      'Kaaabbba',
      'Kaccccaa',
      'Kcccccca',
      'Kcceeccy',
      'Kcceeccy',
      'Kcccccca',
      'Kaccccaa',
      'Kaaaaaaa',
      'Kbabbabb',
      'Kaabaaba',
      '.KKabbab',
      '...KKKKK',
    ],
  },
  fox: {
    palette: { a: '#dd6b2f', b: '#8f3d18', w: '#fdf1e6', k: INK },
    half: [
      'KK......',
      'KbK.....',
      'KbbK....',
      'KabaKKKK',
      'Kaaaaaaa',
      'Kaaaaaaa',
      'Kaaaaaaa',
      'Kaaeaaaa',
      'Kaaeaaaa',
      'Kwaaaaaa',
      'Kwwwaaaa',
      'Kwwwwwaa',
      '.Kwwwwwk',
      '..KKwwwk',
      '....KKww',
      '......KK',
    ],
  },
  rabbit: {
    palette: { a: '#d5d0da', b: '#eaa3b3', w: '#ffffff', n: '#d8667f', p: '#eab8c4' },
    half: [
      '..KKK...',
      '.KaaaK..',
      '.KabaK..',
      '.KabaK..',
      '.KabaK..',
      '.KabaKKK',
      'Kaaaaaaa',
      'Kaaaaaaa',
      'Kaaeaaaa',
      'Kaaeaaaa',
      'Kaaaaaan',
      'Kppaaaww',
      'Kaaaawww',
      'Kaaaaaww',
      '.KKaaaaa',
      '...KKKKK',
    ],
  },
  koala: {
    palette: { a: '#98a0aa', b: '#dcb3bd', w: '#d9dde2', k: '#343a46' },
    half: [
      '.KKK....',
      'KaaaK...',
      'KabbaKKK',
      'Kabbaaaa',
      'Kabaaaaa',
      'KKaaaaaa',
      '.Kaaaaaa',
      '.Kaaaaaa',
      '.Kaeaakk',
      '.Kaeaakk',
      '.Kaaaakk',
      '.Kaaaakk',
      '.Kaaaaaa',
      '.KKaawww',
      '..KKaaww',
      '....KKKK',
    ],
  },
  frog: {
    palette: { a: '#62ab45', b: '#3f7d2c', w: '#ffffff', d: '#2f6424', c: '#cfe6a4' },
    half: [
      '..KKK...',
      '.KwwwK..',
      'KawewK..',
      'KawewKKK',
      'Kaawwaaa',
      'Kaaaaaaa',
      'Kaaaaaaa',
      'Kaaaaada',
      'Kaaaaaaa',
      'Kaaaaaaa',
      'Kdaaaaaa',
      'Kadddddd',
      'Kacccccc',
      'Kacccccc',
      '.KKccccc',
      '...KKKKK',
    ],
  },
  penguin: {
    palette: { a: '#33415e', b: '#26314a', w: '#f6f8fb', y: '#f0992e', p: '#f2b6c0' },
    half: [
      '....KKKK',
      '..KKaaaa',
      '.Kaaaaaa',
      '.Kaaaaaa',
      'Kaaaaaaa',
      'Kaawwaaa',
      'Kawwwwaa',
      'Kawwewww',
      'Kawwewww',
      'Kawwwwwy',
      'Kawpwwyy',
      'Kaawwwwy',
      'Kaaawwww',
      'Kbaaawww',
      '.KKaaaaa',
      '...KKKKK',
    ],
  },
  dog: {
    palette: { a: '#c99a5e', b: '#7d5230', w: '#fff6ea', k: INK, p: '#dc6f7d' },
    half: [
      '..KKKKKK',
      '.Kbaaaaw',
      'Kbbaaaaw',
      'Kbbbaaaw',
      'Kbbbaaaw',
      'Kbbbaaaw',
      'Kbbbaaaw',
      'Kbbaeaaw',
      'Kbbaeaaw',
      'Kbbaaawk',
      'Kbbaawwk',
      'Kbbaawww',
      '.KKaawwp',
      '..Kaaawp',
      '..KKaaaw',
      '....KKKK',
    ],
  },
  bear: {
    palette: { a: '#8a5a38', b: '#5f3b22', c: '#dcb68c', k: INK },
    half: [
      '.KKK....',
      'KaaaK...',
      'KabbaKKK',
      'Kabaaaaa',
      'KKaaaaaa',
      'Kaaaaaaa',
      'Kaaaaaaa',
      'Kaaeaaaa',
      'Kaaeaaaa',
      'Kaaaaccc',
      'Kaaacckk',
      'Kaaaccck',
      'Kaaaaccc',
      'Kbaaaaaa',
      '.KKaaaaa',
      '...KKKKK',
    ],
  },
  panda: {
    palette: { a: '#f7f7f5', b: '#343039', d: '#343039', w: '#ffffff', k: INK },
    half: [
      '.KKK....',
      'KbbbK...',
      'KbbbbKKK',
      'Kbbaaaaa',
      'KKaaaaaa',
      'Kaaaaaaa',
      'Kaaddaaa',
      'Kadddaaa',
      'Kaddwdaa',
      'Kaddddaa',
      'Kaaddaak',
      'Kaaaaaak',
      'Kaaaaaaa',
      'Kaaaaaaa',
      '.KKaaaaa',
      '...KKKKK',
    ],
  },
  tiger: {
    palette: { a: '#f09a2c', b: '#33231d', w: '#fff3df', n: '#d8667f', p: '#fbd6a8' },
    half: [
      '.KK.....',
      'KaaK....',
      'KapaKKKK',
      'Kapaaabb',
      'Kaaaaaaa',
      'Kaaaabbb',
      'Kbbaaaaa',
      'Kaaeaaaa',
      'Kaaeaaaa',
      'Kbbaaaan',
      'Kaaaawww',
      'Kbbaawww',
      'Kaaaawww',
      'Kbbaaaww',
      '.KKaaaaa',
      '...KKKKK',
    ],
  },
  pig: {
    palette: { a: '#f2a3b2', b: '#d67c90', c: '#f9c6cf', k: '#a94f66' },
    half: [
      'KKK.....',
      'KbbKK...',
      'KbbbaKKK',
      'Kbbaaaaa',
      'Kaaaaaaa',
      'Kaaaaaaa',
      'Kaaaaaaa',
      'Kaaeaaaa',
      'Kaaeaaaa',
      'Kaaaaccc',
      'Kaaacccc',
      'Kaaacckc',
      'Kaaacccc',
      'Kaaaaccc',
      '.KKaaaaa',
      '...KKKKK',
    ],
  },
} as const satisfies Record<string, { palette: Record<string, string>; half: PixelMap }>;

export type Animal = keyof typeof HALVES;
export const ANIMALS = Object.keys(HALVES) as Animal[];
export const isAnimal = (name: string): name is Animal => Object.hasOwn(HALVES, name);

/** An animal's colours by letter. */
export const animalPalette = (animal: Animal): Readonly<Record<string, string>> => ({
  K: INK,
  e: INK,
  ...HALVES[animal].palette,
});

/** An animal's head from the front. */
export const animalHead = (animal: Animal): PixelMap =>
  HALVES[animal].half.map((half) => half + [...half].reverse().join(''));

/** Whether a letter is of the face rather than the fur or the outline. */
const isFace = (letter: string) => !'.Kab'.includes(letter);

/** The same head from behind: fur where the face was. */
export const animalBack = (animal: Animal): PixelMap =>
  animalHead(animal).map((line) => [...line].map((c) => (isFace(c) ? 'a' : c)).join(''));

/** The same head turned right: its face slid to that side over the fur. */
export function animalSide(animal: Animal): PixelMap {
  const front = animalHead(animal);
  return animalBack(animal).map((line, y) =>
    [...line]
      .map((fur, x) => {
        const face = front[y]?.[x - 3] ?? '.';
        return isFace(face) && fur !== 'K' && fur !== '.' ? face : fur;
      })
      .join(''),
  );
}
