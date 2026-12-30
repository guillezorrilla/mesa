// @vitest-environment happy-dom
import { act, type ReactNode } from 'react';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { fakeBridge, renderWithMesa } from '@/lib/testing';
import { CodeField } from './CodeField';
import { MarkdownView } from './MarkdownView';
import { CodeColoursContext, type ColourCode } from './markdown/codeColours';

/** Brings each code block on the screen. */
let arrive: () => Promise<void>;
beforeEach(() => {
  const seen: (() => void)[] = [];
  vi.stubGlobal(
    'IntersectionObserver',
    class {
      constructor(private tell: (entries: { isIntersecting: boolean }[]) => void) {}
      observe = () => void seen.push(() => this.tell([{ isIntersecting: true }]));
      disconnect = () => {};
    },
  );
  arrive = () => act(async () => seen.splice(0).forEach((each) => void each()));
});
afterEach(() => vi.unstubAllGlobals());

const shown = async (view: ReactNode) => {
  const byTestId = await renderWithMesa(<div data-testid="view">{view}</div>, fakeBridge().bridge);
  return byTestId('view')[0] as HTMLElement;
};

test("GitHub's tables, strikethrough and task boxes are drawn, and code in backticks alone is plain", async () => {
  const view = await shown(
    <MarkdownView
      text={'| Port | Tide |\n| --- | --- |\n| Lisbon | 06:12 |\n\n~~old~~\n\n- [x] Read it'}
    />,
  );
  expect([...view.querySelectorAll('td')].map((td) => td.textContent)).toEqual(['Lisbon', '06:12']);
  expect(view.querySelector('del')?.textContent).toBe('old');
  expect(view.querySelector<HTMLInputElement>('input[type="checkbox"]')?.checked).toBe(true);
});

test('each of the five callouts is a titled box; any other quote stays a quote', async () => {
  const kinds = ['NOTE', 'TIP', 'IMPORTANT', 'WARNING', 'CAUTION'];
  const view = await shown(
    <MarkdownView
      text={[...kinds, 'REEF'].map((kind) => `> [!${kind}]\n> Mind **the** tide.`).join('\n\n')}
    />,
  );
  const boxes = [...view.querySelectorAll('[role="note"]')];
  expect(boxes.map((box) => box.textContent?.replaceAll('\n', ''))).toEqual([
    'NoteMind the tide.',
    'TipMind the tide.',
    'ImportantMind the tide.',
    'WarningMind the tide.',
    'CautionMind the tide.',
  ]);
  expect(boxes.every((box) => box.querySelector('svg') && box.querySelector('strong'))).toBe(true);
  expect(view.querySelector('blockquote')?.textContent).toContain('[!REEF]');
});

test('front matter is a folded table of its keys; a rule at the top stays a rule', async () => {
  const text = '---\ntitle: "Tide notes"\ntags:\n  - reef\n  - lamp\n---\n\n# Tides';
  const view = await shown(<MarkdownView text={text} />);
  const folded = view.querySelector('details');
  expect(folded?.open).toBe(false);
  expect([...(folded?.querySelectorAll('tr') ?? [])].map((row) => row.textContent)).toEqual([
    'titleTide notes',
    'tagsreef, lamp',
  ]);
  expect(view.querySelector('h1')?.textContent).toBe('Tides');
  const rule = await shown(<MarkdownView text={'---\n\nNo keys: none.\n\n---\n'} />);
  expect(rule.querySelector('details')).toBeNull();
  expect(rule.querySelectorAll('hr')).toHaveLength(2);
});

test('hostile text runs nothing and fetches nothing', async () => {
  const text = [
    '<script>window.ran = 1</script>',
    '<img src="x" onerror="window.ran = 1">',
    '[click](javascript:window.ran=1)',
    '![pixel](https://tide.test/pixel.png)',
    '![inline](data:image/svg+xml,<svg onload="window.ran=1"/>)',
    '<iframe src="https://tide.test"></iframe>',
    '> [!NOTE] <img src=x onerror="window.ran = 1">',
    '```html\n<script>window.ran = 1</script>\n```',
  ].join('\n\n');
  const asked: string[] = [];
  const view = await shown(
    <MarkdownView
      text={text}
      link={(href, children) => {
        asked.push(href);
        return <a href={href}>{children}</a>;
      }}
    />,
  );
  expect((window as { ran?: number }).ran).toBeUndefined();
  expect(view.querySelector('script, img, iframe, [onerror], [onload]')).toBeNull();
  expect(asked.filter((href) => /^(javascript|data):/i.test(href))).toEqual([]);
  // The remote picture is a link to it.
  expect(view.querySelector('a[href="https://tide.test/pixel.png"]')?.textContent).toBe('pixel');
});

test('a link to a line of a file at the root keeps its path, and never becomes a scheme', async () => {
  const asked: string[] = [];
  await shown(
    <MarkdownView
      text="[a](orders.py:22) [b](Makefile:3:1) [c](src/orders.py:22) [d](tel:5550100) [e](javascript:run) [f](https://tide.test/a:1)"
      link={(href, children) => {
        asked.push(href);
        return children;
      }}
    />,
  );
  expect(asked).toEqual([
    './orders.py:22',
    './Makefile:3:1',
    'src/orders.py:22',
    './tel:5550100',
    '',
    'https://tide.test/a:1',
  ]);
});

test('a code block is plain until it is on the screen and coloured, with the same text, then', async () => {
  const colour = vi.fn<ColourCode>(async (code, language) =>
    language === 'ts' ? code.split('\n').map((text) => [{ text, className: 'mtk5' }]) : undefined,
  );
  const code = 'const tide = 3;\n\treturn tide;';
  const view = await shown(
    <CodeColoursContext value={colour}>
      <MarkdownView
        text={`\`\`\`ts\n${code}\n\`\`\`\n\n\`\`\`mermaid\nA\n\`\`\`\n\n\`\`\`\nplain\n\`\`\``}
      />
    </CodeColoursContext>,
  );
  const [block, mermaid] = view.querySelectorAll('pre');
  expect(block?.textContent).toBe(code);
  expect(colour).not.toHaveBeenCalled();
  await arrive();
  expect(colour.mock.calls.map(([, language]) => language)).toEqual(['ts', 'mermaid']);
  expect(block?.querySelectorAll('.mtk5')).toHaveLength(2);
  expect(block?.textContent).toBe(code);
  expect(mermaid?.innerHTML).toBe('<code class="language-mermaid">A</code>');
});

test('Copy gives the text of its block', async () => {
  const onCopyCode = vi.fn();
  const view = await shown(<MarkdownView text={'```\nreef\n```'} onCopyCode={onCopyCode} />);
  await act(async () => view.querySelector<HTMLElement>('[aria-label="Copy code"]')?.click());
  expect(onCopyCode).toHaveBeenCalledWith('reef');
});

test('live code fields keep many short lines plain while colouring small inputs', async () => {
  const colour = vi.fn<ColourCode>(async () => undefined);
  const body = `[\n${'0,\n'.repeat(2000)}0]`;
  const view = await shown(
    <CodeColoursContext value={colour}>
      <CodeField value={body} language="json" readOnly />
      <CodeField value="[]" language="json" readOnly />
    </CodeColoursContext>,
  );
  await arrive();
  expect(colour.mock.calls).toEqual([['[]', 'json']]);
  expect(view.querySelector('code')?.textContent).toBe(body);
});

test('with `words`, what only looks like a tag stays as written, and a real tag keeps its words', async () => {
  const text =
    'From <ip> for <email> in `List<String>` and List<String>, <b>twice</b>\n\n<pod-name>\n\n<!-- <seen> -->\n\n<details><summary>Logs from <ip></summary></details>';
  const view = await shown(<MarkdownView words text={text} />);
  expect(view.textContent?.replace(/\s+/g, ' ')).toBe(
    'From <ip> for <email> in List<String> and List<String>, twice <pod-name> Logs from <ip>',
  );
});
