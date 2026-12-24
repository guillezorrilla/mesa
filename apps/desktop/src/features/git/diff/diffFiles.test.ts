import { expect, test } from 'vitest';
import { diffMeta } from '@/lib/testing';
import { diffFiles, pathsOf } from './diffFiles';

const line = (right: string) => ({ kind: 'change' as const, left: '', right, newLine: 1 });

test('a new file Git has no hash of is another change once its text is, as one with a hash is', () => {
  const fresh = (text: string) =>
    diffFiles([
      diffMeta('diff --git a/kelp.md b/kelp.md'),
      diffMeta('new file mode 100644'),
      line(text),
    ])[0];
  expect(fresh('kelp')?.mark).toBe(fresh('kelp')?.mark);
  expect(fresh('kelp')?.mark).not.toBe(fresh('gull')?.mark);
  const hashed = (hash: string) =>
    diffFiles([diffMeta('diff --git a/a b/a'), diffMeta(`index 111..${hash} 100644`)])[0]?.mark;
  expect(hashed('222')).not.toBe(hashed('333'));
});

test("a rename's diff is read by both its paths", () => {
  const [moved] = diffFiles([
    diffMeta('diff --git a/reef.md b/cove.md'),
    diffMeta('rename from reef.md'),
    diffMeta('rename to cove.md'),
  ]);
  expect(moved && pathsOf(moved)).toEqual(['reef.md', 'cove.md']);
});
