import type { PhonePr } from '@mesa/core/phone';
import { expect, test } from 'vitest';
import { bucketChoices, groupPrs, prQueue } from './prGroups';

const pr = (number: number, bucket: string): PhonePr => ({
  project: 'tide-pool',
  number,
  title: `PR ${number}`,
  author: 'lee-park',
  branch: `b${number}`,
  bucket,
  updatedAt: '2026-11-12T10:00:00Z',
  url: `https://github.com/example/tide-pool/pull/${number}`,
});

test('PRs group in bucket order, empty buckets left out, an unknown one last', () => {
  const sections = groupPrs([pr(1, 'waiting'), pr(2, 'need'), pr(3, 'later'), pr(4, 'need')]);
  expect(sections.map((s) => [s.title, s.data.map((p) => p.number)])).toEqual([
    ['Needs your review', [2, 4]],
    ['Waiting on the author', [1]],
    ['Other', [3]],
  ]);
});

test('the status picker counts each listed bucket under All; one bucket alone gives none', () => {
  const sections = groupPrs([pr(1, 'waiting'), pr(2, 'need'), pr(4, 'need')]);
  expect(bucketChoices(sections)).toEqual([
    { value: '', label: 'All statuses', count: 3 },
    { value: 'need', label: 'To review', count: 2 },
    { value: 'waiting', label: 'Waiting', count: 1 },
  ]);
  expect(bucketChoices(groupPrs([pr(1, 'need')]))).toEqual([]);
});

test('PR search respects both filters, keeps them on a miss and ignores stale choices', () => {
  const target = { ...pr(1, 'need'), title: 'Fix tides', author: 'Sam' };
  const elsewhere = { ...target, project: 'pier' };
  const prs = [target, pr(2, 'waiting'), elsewhere];
  for (const query of ['tides', '#1', ' sam ', 'TIDE-POOL']) {
    const { sections } = prQueue(prs, 'tide-pool', 'need', query);
    expect(sections.flatMap((s) => s.data)).toEqual([target]);
  }
  const miss = prQueue(prs, 'tide-pool', 'waiting', 'sam');
  expect(miss.sections).toEqual([]);
  expect(miss.projects.map((p) => [p.label, p.count])).toEqual([
    ['All projects', 3],
    ['pier', 1],
    ['tide-pool', 2],
  ]);
  expect(miss.bucket).toBe('waiting');
  const fresh = prQueue([elsewhere], 'tide-pool', 'waiting', '');
  expect(fresh).toMatchObject({ project: '', bucket: '', sections: [{ data: [elsewhere] }] });
});
