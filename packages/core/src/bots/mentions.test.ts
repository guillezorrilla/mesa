import { expect, test } from 'vitest';
import { mentioned } from './mentions.js';

const bots = [{ name: 'everyone' }, { name: 'reef' }, { name: 'gull' }];
const names = (text: string) => mentioned(text, bots).map(({ name }) => name);

test('names in a link, an address or a code block ask no bot', () => {
  expect(names('@reef see https://example.org/issue-@everyone or a@gull.example')).toEqual([
    'reef',
  ]);
  const fence = '```';
  expect(names(`${fence}js\nconst f = "${fence}";\n// @everyone hi\n${fence}\n@reef look`)).toEqual(
    ['reef'],
  );
  expect(names(`@gull\n${fence}\n// @everyone, never closed`)).toEqual(['gull']);
  expect(names(`${fence}pnpm test${fence}\n@reef why does this fail?`)).toEqual(['reef']);
});
