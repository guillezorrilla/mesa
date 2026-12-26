import { expect, test } from 'vitest';
import { thrown } from '../testing/index.js';
import { repositoryUrl } from './project-url.js';

test('repository URLs and Mesa links validate before any checkout', () => {
  expect(repositoryUrl('https://example.com/team/Lantern-Cove.git')).toEqual({
    url: 'https://example.com/team/Lantern-Cove.git',
    slug: 'lantern-cove',
  });
  expect(repositoryUrl('mesa://clone?url=https%3A%2F%2Fexample.com%2Fteam%2Fone.git')).toEqual({
    url: 'https://example.com/team/one.git',
    slug: 'one',
  });
  expect(repositoryUrl('git@example.com:team/one.git').slug).toBe('one');
  expect(repositoryUrl('tide_1@example.com:team/one.git').slug).toBe('one');
  expect(repositoryUrl('ssh://tide@example.com/team/one.git').slug).toBe('one');
  for (const input of [
    'ssh://-oProxyCommand=x@example.com/repo',
    '-oProxyCommand=x@example.com:repo',
    'https://tide@example.com/repo',
    'file:///tmp/repo',
    'http://example.com/repo',
    'https://user:secret@example.com/repo',
    'https://example.com',
    'https://example.com/team/%XX.git',
    'mesa://clone?url=https%3A%2F%2Fexample.com%2Frepo&extra=1',
  ]) {
    expect(thrown(() => repositoryUrl(input)).code).toBe('usage');
  }
});
