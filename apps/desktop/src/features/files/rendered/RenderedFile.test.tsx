// @vitest-environment happy-dom
import { readdirSync, readFileSync } from 'node:fs';
import { act } from 'react';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import {
  click,
  editorConfig,
  envelope,
  fakeBridge,
  fakePlatform,
  fill,
  menuItems,
  press,
  renderWithMesa,
} from '@/lib/testing';
import { shownEditor } from '@/lib/testing/editor';
import { FileArea } from '../area/FileArea';
import { loadMonaco } from '../editor/monaco/loadMonaco';
import { bufferOf, textOf } from '../tabs/buffer';
import type { FileTabs } from '../tabs/fileTabs';
import { FileTabsRoot, useFileTabs } from '../tabs/useFileTabs';
import { RenderedFile } from './RenderedFile';

const NOTE =
  '# Tides\n\nThe **spring** tide.\n\n## Ports\n\nSee [the lamp](lamp.txt), [ports](#ports) and [the web](https://tide.test/).\n';
const files: Record<string, string> = { 'docs/tides.md': NOTE, 'docs/lamp.txt': 'Lit.\n' };
const checkout = { project: 'lantern-cove', path: '/tmp/lantern-cove', registered: true };
const PLACE = { key: 'test', project: 'lantern-cove' };

beforeEach(() => localStorage.clear());
afterEach(() => vi.restoreAllMocks());

let tabs: FileTabs;
function Area(props: { onWebLink?: (url: string) => void }) {
  tabs = useFileTabs(PLACE);
  return <FileArea tabs={tabs} project="lantern-cove" wholeScreen {...props} />;
}
async function shown(
  over: Parameters<typeof fakeBridge>[0] = {},
  onWebLink?: (url: string) => void,
) {
  const fake = fakeBridge({
    'files read': (args) => {
      const path = args.at(-1) ?? '';
      const text = files[path] ?? '';
      return envelope({ checkout, path, text, revision: 'a'.repeat(64), lines: 1 });
    },
    'files write': () => envelope({ path: 'docs/tides.md', revision: 'b'.repeat(64) }),
    ...over,
  });
  const platform = fakePlatform();
  const byTestId = await renderWithMesa(
    <FileTabsRoot>
      <Area onWebLink={onWebLink} />
    </FileTabsRoot>,
    fake.bridge,
    platform,
  );
  await act(() => tabs.open({ path: 'docs/tides.md' }));
  return { ...fake, platform, text: () => byTestId('markdown-preview')[0] };
}
const named = (label: string) =>
  document.querySelector<HTMLElement>(`[aria-label="${label}"]`) ?? undefined;
const view = () => document.querySelector('[role=radio][data-state=checked]')?.textContent;
const key = (init: KeyboardEventInit) =>
  act(async () => {
    window.dispatchEvent(new KeyboardEvent('keydown', { metaKey: true, bubbles: true, ...init }));
  });

test('a Markdown file opens rendered, and its key goes on to the source and the changes', async () => {
  const { text } = await shown({ 'files head': () => envelope({ text: NOTE }) });
  expect(view()).toBe('Rendered');
  expect(text()?.querySelector('h1')?.textContent).toBe('Tides');
  await key({ key: 'v', shiftKey: true });
  expect(view()).toBe('Source');
  expect((await shownEditor()).text()).toBe(NOTE);
  await key({ key: 'v', shiftKey: true });
  expect(view()).toBe('Changes');
  await key({ key: 'v', shiftKey: true });
  expect(view()).toBe('Rendered');
});

test('it opens as its source by the setting, at a line, and with edits not saved', async () => {
  await shown({ config: editorConfig({ markdown: 'source' }) });
  expect(view()).toBe('Source');
  await shown({ config: editorConfig({ autosave: false }) });
  expect(view()).toBe('Rendered');
  await act(() => tabs.open({ path: 'docs/tides.md', line: 3 }));
  expect(view()).toBe('Source');
  const editor = await shownEditor();
  expect(editor.line()).toBe(3);
  await editor.type('# Ebb');
  const { active = '' } = tabs.state();
  await act(async () => tabs.setView(active, 'rendered'));
  await act(() => tabs.open({ path: 'docs/tides.md' }));
  expect(view()).toBe('Source');
});

test('a file over 1 MB opens as its source and is rendered when asked', async () => {
  const large = `# Tides\n\n${'x'.repeat(1_000_001)}`;
  const { text } = await shown({
    'files read': () =>
      envelope({
        checkout,
        path: 'docs/tides.md',
        text: large,
        revision: 'a'.repeat(64),
        lines: 3,
      }),
  });
  expect(view()).toBe('Source');
  await click(
    [...document.querySelectorAll('button')].find((b) => b.textContent === 'Open rendered'),
  );
  expect(text()?.querySelector('h1')?.textContent).toBe('Tides');
});

test('opened for the keyboard, the text has it', async () => {
  const { text } = await shown();
  await act(() => tabs.open({ path: 'docs/tides.md', focus: true }));
  expect(view()).toBe('Rendered');
  expect(document.activeElement).toBe(text());
});

test('the text starts where its source was scrolled to', async () => {
  const { text } = await shown();
  await key({ key: 'v', shiftKey: true });
  const { editor } = await shownEditor();
  const state = editor.saveViewState();
  if (!state) throw new Error('the editor has no state');
  const position = { lineNumber: 5, column: 1 };
  vi.spyOn(editor, 'saveViewState').mockReturnValue({
    ...state,
    viewState: { ...state.viewState, firstPosition: position },
  });
  const scrolled = vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(() => {});
  await act(async () => tabs.setView(tabs.state().active ?? '', 'rendered'));
  expect(text()).toBeDefined();
  expect((scrolled.mock.contexts[0] as Element).textContent).toBe('Ports');
});

test('a double click on a paragraph, or Edit, goes to its line in the source', async () => {
  const { text } = await shown();
  await act(async () => {
    text()
      ?.querySelector('p')
      ?.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
  });
  expect(view()).toBe('Source');
  expect((await shownEditor()).line()).toBe(3);
  await key({ key: 'v', shiftKey: true });
  await key({ key: 'v', shiftKey: true });
  await click(named('Edit'));
  expect(view()).toBe('Source');
});

test('a relative link opens its file here, a web link goes where the setting says', async () => {
  const onWebLink = vi.fn();
  const { text } = await shown({}, onWebLink);
  const link = (words: string) =>
    [...(text()?.querySelectorAll('button') ?? [])].find((b) => b.textContent === words);
  await click(link('the web'));
  expect(onWebLink).toHaveBeenCalledWith('https://tide.test/');
  const scrolled = vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(() => {});
  await click(link('ports'));
  expect((scrolled.mock.contexts[0] as Element).textContent).toBe('Ports');
  await click(link('the lamp'));
  expect((await shownEditor()).text()).toBe('Lit.\n');
});

test('the outline lists the headings, goes to one and stays open for the next file', async () => {
  await shown();
  expect(named('Outline')?.tagName).toBe('BUTTON');
  await click(named('Outline'));
  const outline = () => document.querySelector('nav[aria-label="Outline"]');
  const items = [...(outline()?.querySelectorAll('button') ?? [])];
  expect(items.map((item) => item.textContent)).toEqual(['Tides', 'Ports']);
  expect(outline()?.querySelector('[aria-current]')).not.toBeNull();
  const scrolled = vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(() => {});
  await click(items[1]);
  expect((scrolled.mock.contexts[0] as Element).tagName).toBe('H2');
  await shown();
  expect(outline()).not.toBeNull();
});

test('find counts the matches and goes through them, and Escape gives the text back', async () => {
  const { text } = await shown();
  text()?.focus();
  await key({ key: 'f' });
  const field = named('Find in the text') as HTMLInputElement;
  expect(document.activeElement).toBe(field);
  await fill(field, 'the');
  const said = () => field.closest('search')?.querySelector('[role=status]')?.textContent;
  expect(said()).toBe('1 of 3');
  await press(field, 'Enter');
  expect(said()).toBe('2 of 3');
  await press(field, 'Enter', { shiftKey: true });
  await click(named('Previous match'));
  expect(said()).toBe('3 of 3');
  await fill(field, 'heron');
  expect(said()).toBe('No match');
  await press(field, 'Escape');
  expect(named('Find in the text')).toBeUndefined();
  expect(document.activeElement).toBe(text());
});

test('find passes over what is folded, and only the person moves the text', async () => {
  files['docs/tides.md'] = '---\ntitle: tide\n---\n\nThe tide.\n\nA tide.\n';
  const { text } = await shown();
  files['docs/tides.md'] = NOTE;
  text()?.focus();
  await key({ key: 'f' });
  const field = named('Find in the text') as HTMLInputElement;
  const scrolled = vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(() => {});
  await fill(field, 'tide');
  const said = () => field.closest('search')?.querySelector('[role=status]')?.textContent;
  expect(said()).toBe('1 of 2');
  expect(scrolled).toHaveBeenCalled();
  scrolled.mockClear();
  const last = text()?.querySelector('p:last-of-type');
  await act(async () => void last?.append(' More tide.'));
  expect(said()).toBe('1 of 3');
  expect(scrolled).not.toHaveBeenCalled();
  await press(field, 'Enter');
  expect(scrolled).toHaveBeenCalledOnce();
});

test('Copy all has the file, the menu the words or the source of the selection', async () => {
  const { platform, text } = await shown();
  await click(named('Copy all'));
  expect(platform.pasteboard.at(-1)).toBe(NOTE);
  const paragraph = text()?.querySelector('p') as HTMLElement;
  const range = document.createRange();
  range.selectNodeContents(paragraph);
  window.getSelection()?.removeAllRanges();
  window.getSelection()?.addRange(range);
  for (const [label, copied] of [
    ['Copy', 'The spring tide.'],
    ['Copy as Markdown', 'The **spring** tide.'],
  ] as const) {
    await act(async () => {
      paragraph.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));
    });
    await click(menuItems().find((item) => item.textContent === label));
    expect(platform.pasteboard.at(-1)).toBe(copied);
  }
});

test('reading it never writes: every document of this repo is byte for byte the same', async () => {
  const root = `${import.meta.dirname}/../../../../../../`;
  const docs = readdirSync(`${root}docs`, { recursive: true, encoding: 'utf8' })
    .filter((path) => path.endsWith('.md'))
    .map((path) => `docs/${path}`);
  expect(docs.length).toBeGreaterThan(20);
  const { bridge, calls } = fakeBridge();
  const monaco = await loadMonaco();
  for (const path of ['CONTEXT.md', ...docs]) {
    const text = readFileSync(root + path, 'utf8');
    const edited = vi.fn();
    const buffer = bufferOf(monaco, { text }, path, edited);
    const tab = {
      id: path,
      path,
      view: 'rendered',
      ready: true,
      dirty: false,
      saving: false,
    } as const;
    const byTestId = await renderWithMesa(
      <RenderedFile
        tabs={tabs}
        tab={tab}
        project="lantern-cove"
        buffer={buffer}
        outline
        onCopy={() => {}}
      />,
      bridge,
    );
    expect(byTestId('markdown-preview')[0]?.textContent?.length).toBeGreaterThan(0);
    expect(textOf(buffer) === text, path).toBe(true);
    expect(edited).not.toHaveBeenCalled();
    buffer.model.dispose();
  }
  expect(calls.filter(([, , verb]) => verb === 'write')).toEqual([]);
}, 120_000);
