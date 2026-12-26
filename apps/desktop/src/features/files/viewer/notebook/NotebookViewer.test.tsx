// @vitest-environment happy-dom
import { expect, test } from 'vitest';
import { fakeBridge, renderWithMesa } from '@/lib/testing';
import { NotebookViewer } from './NotebookViewer';

const draw = async (notebook: unknown) => {
  const { bridge, calls } = fakeBridge();
  const text = typeof notebook === 'string' ? notebook : JSON.stringify(notebook);
  await renderWithMesa(
    <NotebookViewer name="tides.ipynb" text={text} parts={{}} place={{ current: null }} />,
    bridge,
  );
  return calls;
};
const code = (...outputs: object[]) => ({
  nbformat: 4,
  metadata: { language_info: { name: 'python' } },
  cells: [{ cell_type: 'code', source: ['print(1)\n', 'depth'], execution_count: 3, outputs }],
});
const result = (data: object) => ({ output_type: 'execute_result', data });

test('shows the text, the code with its number, and what it gave', async () => {
  const notebook = code(
    { output_type: 'stream', name: 'stdout', text: ['low ', 'tide\n'] },
    { output_type: 'error', ename: 'E', evalue: 'x', traceback: ['\x1b[31mTideError\x1b[0m'] },
    result({ 'image/png': 'aGk=\n', 'text/plain': '<Figure>' }),
  );
  await draw({
    ...notebook,
    cells: [{ cell_type: 'markdown', source: '# Tides' }, ...notebook.cells],
  });
  const body = document.body.textContent;
  expect(document.querySelector('h1')?.textContent).toBe('Tides');
  expect(body).toContain('[3]');
  expect(body).toContain('print(1)\ndepth');
  expect(body).toContain('low tide');
  expect(body).toContain('TideError');
  expect(body).not.toContain('<Figure>');
  expect(document.querySelector<HTMLImageElement>('img[alt=Output]')?.src).toMatch(/^blob:/);
});

test('reads the older format', async () => {
  const cell = {
    cell_type: 'code',
    input: 'depth',
    prompt_number: 7,
    outputs: [{ output_type: 'pyout', text: ['4.5'] }],
  };
  await draw({
    nbformat: 3,
    worksheets: [{ cells: [{ cell_type: 'heading', level: 2, source: 'Moorings' }, cell] }],
  });
  expect(document.querySelector('h2')?.textContent).toBe('Moorings');
  expect(document.body.textContent).toContain('[7]');
  expect(document.body.textContent).toContain('4.5');
});

test('a table saved as HTML is drawn, and nothing in it runs, loads or can be pressed', async () => {
  const html =
    '<style>body{display:none}</style><script>window.ran = 1</script>' +
    '<table onclick="window.ran=1" style="background:url(https://example.com/a)"><thead><tr><th colspan="2">Berth</th></tr></thead>' +
    '<tbody><tr><td><a href="javascript:window.ran=1">North</a></td><td><img src="https://example.com/b.png" onerror="window.ran=1" alt="lamp"></td></tr></tbody></table>' +
    '<iframe src="https://example.com"></iframe><form action="https://example.com"><input name="q"><button>Send</button></form>' +
    '<svg onload="window.ran=1"><use href="https://example.com/c.svg#d"/></svg><object data="https://example.com/e"></object>';
  const calls = await draw(code(result({ 'text/html': html })));
  const table = document.querySelector('table');
  expect(table?.querySelector('th')?.getAttribute('colspan')).toBe('2');
  expect(table?.textContent).toBe('BerthNorthlamp');
  const section = document.querySelector('section[aria-label="tides.ipynb"]');
  expect(
    section?.querySelectorAll('script, style, iframe, form, input, button, svg, object, img, a'),
  ).toHaveLength(0);
  expect(section?.innerHTML).not.toMatch(/example\.com|javascript:|\son\w+=/);
  expect('ran' in window).toBe(false);
  expect(calls).toEqual([]);
});

test('a page that is only a script shows its plain text, and an SVG is only ever an image', async () => {
  await draw(
    code(
      result({ 'text/html': '<script>window.ran = 1</script>', 'text/plain': '<Chart of tides>' }),
      result({
        'image/svg+xml': '<svg xmlns="http://www.w3.org/2000/svg" onload="window.ran=1"/>',
      }),
    ),
  );
  expect(document.body.textContent).toContain('<Chart of tides>');
  expect(document.querySelector('svg[onload]')).toBeNull();
  expect(document.querySelectorAll('img[alt=Output]')).toHaveLength(1);
  expect('ran' in window).toBe(false);
});

test.each([['{ not json'], ['[]'], ['{"cells": 4}']])(
  '%s says why it does not read',
  async (text) => {
    await draw(text);
    expect(document.querySelector('[role=alert]')?.textContent).toContain('could not be read');
  },
);
