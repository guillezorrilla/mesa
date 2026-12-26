// @vitest-environment happy-dom
import { beforeEach, expect, test } from 'vitest';
import { idOf } from './tab';
import { createTabList } from './tabList';

beforeEach(() => localStorage.clear());

const opened = (count: number) => {
  const list = createTabList('tabs-test');
  for (let index = 0; index < count; index++) {
    const path = `f${index}.md`;
    list.add({ id: idOf({ path }), path, view: 'edit', ready: true, dirty: false, saving: false });
  }
  return list;
};
const id = (path: string) => idOf({ path });

test('with twenty files open, the saved one looked at longest ago makes room', () => {
  expect(opened(19).spare()).toBeUndefined();
  localStorage.clear();
  const list = opened(20);
  list.show(id('f0.md'));
  list.patch(id('f1.md'), { dirty: true });
  expect(list.spare()).toBe(id('f2.md'));
  for (const { id } of list.files()) list.patch(id, { dirty: true });
  expect(list.spare()).toBeUndefined();
});

test('a renamed file shown is the one shown after a restart', () => {
  const list = opened(3);
  list.show(id('f1.md'));
  list.patch(id('f1.md'), { path: 'tide.md' });
  const { tabs, active } = createTabList('tabs-test').state();
  expect(tabs).toHaveLength(3);
  expect(active).toBe(id('tide.md'));
});
