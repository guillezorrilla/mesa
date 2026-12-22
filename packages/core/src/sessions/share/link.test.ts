import { expect, test } from 'vitest';
import { isAppShareLink, isShareLink } from './link.js';

const id = 'a'.repeat(22);
const key = 'A'.repeat(43);

test('a share link is the page form or the app form, whole', () => {
  expect(isShareLink(`https://mesaai.dev/s/${id}#${key}`)).toBe(true);
  // The site's address from before: such links are still out there.
  expect(isShareLink(`https://mesa-hq.pages.dev/s/${id}#${key}`)).toBe(true);
  expect(isShareLink(`mesa://share/${id}#${key}`)).toBe(true);
  expect(isAppShareLink(`mesa://share/${id}#${key}`)).toBe(true);
  expect(isAppShareLink(`https://mesaai.dev/s/${id}#${key}`)).toBe(false);
});

test("a link into someone else's bucket has its address after the key", () => {
  expect(isShareLink(`https://mesaai.dev/b#${key}.aHR0cHM`)).toBe(true);
  expect(isShareLink(`https://mesa-hq.pages.dev/b#${key}.aHR0cHM`)).toBe(true);
  expect(isAppShareLink(`mesa://bucket#${key}.aHR0cHM`)).toBe(true);
});

test.each([
  `https://mesaai.dev.evil.example/s/${id}#${key}`,
  `https://mesaai.dev@evil.example/s/${id}#${key}`,
  `https://evil-mesaai.dev/s/${id}#${key}`,
  `https://www.mesaai.dev/s/${id}#${key}`,
  `https://mesaaixdev/s/${id}#${key}`,
  `https://mesaai.dev:8443/s/${id}#${key}`,
  `http://mesaai.dev/s/${id}#${key}`,
  `https://mesaai.dev.evil.example/b#${key}.aHR0cHM`,
  `https://mesa-hq.pages.dev.evil.example/s/${id}#${key}`,
  `https://mesa-hq.pages.dev@evil.example/s/${id}#${key}`,
  `http://mesa-hq.pages.dev/s/${id}#${key}`,
  `mesa://share/evil.example/${id}#${key}`,
  `mesa://evil.example/share/${id}#${key}`,
  `mesa://user@share/${id}#${key}`,
  `mesa://share:80/${id}#${key}`,
  `mesa://share/${id}?store=evil.example#${key}`,
  `mesa://share/${id}#${key}&yes=1`,
  `mesa://share/${id}#${key}\n`,
  `mesa://share/${id}`,
  `mesa://share/%61${'a'.repeat(19)}#${key}`,
  `mesa://bucket#${key}`,
  `mesa://bucket/x#${key}.aHR0cHM`,
  `mesa://bucket#${key}.https://evil.example`,
  `https://mesa-hq.pages.dev/b?x#${key}.aHR0cHM`,
])('anything else is no share link: %s', (link) => {
  expect(isShareLink(link)).toBe(false);
});
