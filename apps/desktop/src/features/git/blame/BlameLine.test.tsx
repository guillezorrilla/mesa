// @vitest-environment happy-dom
import { expect, test, vi } from 'vitest';
import { button, click, envelope, failure, fakeBridge, renderWithMesa } from '@/lib/testing';
import { NavigateContext } from '@/lib/window/useNavigate';
import { BlameLine } from './BlameLine';
import { WhenCommitted } from './WhenCommitted';

const checkout = { project: 'lantern-cove', path: '/src/lantern-cove', registered: true };
const commit = {
  oid: 'c'.repeat(40),
  parents: ['b'.repeat(40)],
  author: 'Robin',
  authoredAt: new Date(Date.now() - 3 * 60 * 60 * 1000).toISOString(),
  subject: 'Light the lamp',
};
const file = { project: 'lantern-cove', path: 'lamp.ts' };
const shown = async (answer: () => ReturnType<typeof envelope | typeof failure>, line = 2) => {
  const navigate = vi.fn();
  const { bridge, calls } = fakeBridge({ 'git blame': answer });
  await renderWithMesa(
    <NavigateContext value={navigate}>
      <BlameLine {...file} line={line} />
      <WhenCommitted {...file}>File history</WhenCommitted>
    </NavigateContext>,
    bridge,
  );
  return { navigate, calls };
};
const blamed = () =>
  envelope({
    checkout,
    path: file.path,
    ranges: [
      { line: 1, end: 2, commit },
      { line: 3, end: 3, commit: null },
    ],
  });

test("the cursor's line names who changed it, when and why, and a click shows that commit", async () => {
  const { navigate } = await shown(blamed);
  await click(button('Robin, 3h: Light the lamp'));
  expect(navigate).toHaveBeenCalledWith({
    kind: 'project',
    name: 'lantern-cove',
    tab: 'git',
    git: { checkout: undefined, commit: { ...commit, refs: [] } },
  });
  expect(document.body.textContent).toContain('File history');
});

test('a changed line says it is not committed yet', async () => {
  await shown(blamed, 3);
  expect(document.body.textContent).toContain('Not committed yet');
});

test('a file whose every line changed since its commit still has its history', async () => {
  await shown(() =>
    envelope({ checkout, path: file.path, ranges: [{ line: 1, end: 3, commit: null }] }),
  );
  expect(document.body.textContent).toMatch(/Not committed yet.*File history/);
});

test('a new file, and one outside Git, show no blame and offer no history', async () => {
  await shown(() => failure('not_found', 'cannot blame lamp.ts: no such path in HEAD'));
  expect(document.body.textContent).not.toMatch(/Not committed yet|File history|cannot blame/);
});
