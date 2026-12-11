import type { Sprite } from './pixels';

// What hangs on a room's back wall, painted in code like the furniture (officeArt.ts).

const BOOKS = ['#c0443f', '#3f7ac0', '#e0b84a', '#4fa56a', '#e8e3d5', '#8c4fb0'];

export const WALL_SPRITES: Record<string, Sprite> = {
  bookshelf: {
    w: 32,
    h: 32,
    ink: '#2a1c10',
    paint: (p) => {
      p('#6b4a2b', 1, 5, 30, 20);
      p('#3a2817', 2, 6, 28, 18);
      p('#8a623a', 1, 14, 30, 2);
      p('#8a623a', 1, 23, 30, 2);
      for (const base of [14, 23])
        for (let i = 0; i < 9; i++) {
          const tall = 5 + ((i * 7 + base) % 3);
          p(BOOKS[(i + base) % BOOKS.length] as string, 3 + i * 3, base - tall, 2, tall);
        }
    },
  },
  window: {
    w: 32,
    h: 32,
    ink: '#3a4254',
    paint: (p) => {
      p('#cfd4dc', 2, 4, 28, 20);
      p('#8ec7ea', 4, 6, 24, 16);
      p('#cfd4dc', 15, 6, 2, 16);
      p('#cfd4dc', 4, 13, 24, 1);
      p('#d8f0fb', 6, 8, 4, 1);
      p('#d8f0fb', 7, 9, 2, 1);
      p('#d8f0fb', 20, 16, 5, 1);
      p('#aab0bb', 1, 24, 30, 2);
    },
  },
  whiteboard: {
    w: 32,
    h: 32,
    ink: '#3a4254',
    paint: (p) => {
      p('#aab0bb', 2, 5, 28, 18);
      p('#f2f4f7', 3, 6, 26, 16);
      for (const [color, x, y, w] of [
        ['#d0483f', 6, 9, 9],
        ['#d0483f', 6, 12, 6],
        ['#3f7ac0', 17, 10, 8],
        ['#3f7ac0', 17, 13, 5],
        ['#3f7ac0', 19, 16, 6],
        ['#4fa56a', 7, 16, 7],
      ] as const)
        p(color, x, y, w, 1);
      p('#8b919c', 6, 23, 20, 1);
    },
  },
  clock: {
    w: 16,
    h: 32,
    ink: '#5a1f1b',
    paint: (p) => {
      p('#d0483f', 5, 8, 6, 12);
      p('#d0483f', 4, 9, 8, 10);
      p('#d0483f', 3, 10, 10, 8);
      p('#f4f5f7', 5, 10, 6, 8);
      p('#f4f5f7', 4, 11, 8, 6);
      p('#2a2f3a', 8, 11, 1, 4);
      p('#2a2f3a', 8, 14, 3, 1);
    },
  },
  painting: {
    w: 16,
    h: 32,
    ink: '#4a3716',
    paint: (p) => {
      p('#b08a4a', 3, 8, 10, 12);
      p('#27324a', 4, 9, 8, 10);
      p('#e0b84a', 6, 11, 3, 3);
      p('#4fa56a', 4, 16, 8, 3);
    },
  },
  painting_wide: {
    w: 32,
    h: 32,
    ink: '#4a3716',
    paint: (p) => {
      p('#b08a4a', 3, 7, 26, 14);
      p('#8ec7ea', 4, 8, 24, 7);
      p('#f4d35e', 21, 9, 3, 3);
      p('#6c7fa3', 8, 11, 6, 3);
      p('#6c7fa3', 10, 9, 2, 2);
      p('#4fa56a', 4, 14, 24, 3);
      p('#3a8a52', 4, 17, 24, 3);
    },
  },
};
