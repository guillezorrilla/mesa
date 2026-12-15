import { expect, test } from 'vitest';
import { slugify } from './project-file.js';

test('slugify', () => {
  expect(slugify('My Repo.v2')).toBe('my-repo-v2');
  expect(slugify('--x--')).toBe('x');
});
